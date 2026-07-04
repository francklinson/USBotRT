use tracing::info;

/// Combined dependency status returned at startup
#[derive(Debug, Clone)]
pub struct DependencyStatus {
    pub usbpcap_installed: bool,
    pub npcap_installed: bool,
    pub usbpcap_interfaces: Vec<String>,
    /// Human-readable error from the last interface enumeration attempt, if any.
    pub interface_error: Option<String>,
}

/// Check if USBPcap driver is installed on the system
pub fn check_usbpcap_installed() -> bool {
    // Check common installation paths
    let paths = [
        r"C:\Program Files\USBPcap\USBPcapCMD.exe",
        r"C:\Program Files (x86)\USBPcap\USBPcapCMD.exe",
    ];

    for path in &paths {
        if std::path::Path::new(path).exists() {
            info!("USBPcap found at: {}", path);
            return true;
        }
    }

    // Check Windows registry
    if let Ok(installed) = check_registry_usbpcap() {
        return installed;
    }

    false
}

/// Check if Npcap (or WinPcap) runtime is installed
/// This provides wpcap.dll needed by the pcap crate at runtime
pub fn check_npcap_installed() -> bool {
    // Check for wpcap.dll in System32
    let system32 = std::env::var("SystemRoot")
        .map(|r| std::path::Path::new(&r).join("System32").join("wpcap.dll"))
        .unwrap_or_else(|_| std::path::Path::new(r"C:\Windows\System32\wpcap.dll").to_path_buf());

    if system32.exists() {
        info!("wpcap.dll found in System32 — Npcap/WinPcap is installed");
        return true;
    }

    // Check Npcap directory
    let npcap_path = r"C:\Program Files\Npcap";
    if std::path::Path::new(npcap_path).exists() {
        info!("Npcap directory found");
        return true;
    }

    // Check Npcap registry
    if let Ok(installed) = check_registry_npcap() {
        return installed;
    }

    // Check WinPcap registry (legacy)
    if let Ok(installed) = check_registry_winpcap() {
        if installed {
            info!("WinPcap found (legacy)");
        }
        return installed;
    }

    false
}

/// Full dependency check — USBPcap driver + Npcap runtime + interfaces
pub fn check_all_dependencies() -> DependencyStatus {
    let usbpcap_installed = check_usbpcap_installed();
    let npcap_installed = check_npcap_installed();

    // Always try to list interfaces when both dependencies are present.
    // If listing fails, preserve the message so the UI can surface it.
    let mut interface_error = None;
    let usbpcap_interfaces = if usbpcap_installed && npcap_installed {
        match list_usbpcap_interfaces() {
            Ok(ifaces) => {
                // If we had to fall back to raw \\.\USBPcapN names, warn the user
                // that Npcap did not enumerate the interfaces normally.
                if ifaces.iter().any(|n| n.starts_with(r"\\.\USBPcap")) {
                    interface_error = Some(format!(
                        "Npcap 未将 USBPcap 枚举为抓包接口，将尝试直接使用 {}。\
                         若抓包失败，请重新安装 Npcap 并勾选 \"WinPcap API-compatible Mode\"。",
                        ifaces.join(", ")
                    ));
                }
                ifaces
            }
            Err(e) => {
                let msg = format!("{}", e);
                tracing::error!("Failed to list USBPcap interfaces: {}", msg);
                interface_error = Some(msg);
                Vec::new()
            }
        }
    } else {
        tracing::warn!(
            "Skipping interface list: usbpcap_installed={}, npcap_installed={}",
            usbpcap_installed,
            npcap_installed
        );
        Vec::new()
    };

    DependencyStatus {
        usbpcap_installed,
        npcap_installed,
        usbpcap_interfaces,
        interface_error,
    }
}

/// Check Windows registry for USBPcap installation
fn check_registry_usbpcap() -> Result<bool, anyhow::Error> {
    use winreg::enums::*;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    // Check HKLM\SOFTWARE\USBPcap
    if hklm.open_subkey_with_flags(r"SOFTWARE\USBPcap", KEY_READ).is_ok() {
        return Ok(true);
    }

    // Check uninstall registry
    let uninstall_paths = [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\USBPcap",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\USBPcap",
    ];

    for path in &uninstall_paths {
        if hklm.open_subkey_with_flags(path, KEY_READ).is_ok() {
            return Ok(true);
        }
    }

    Ok(false)
}

/// Check registry for Npcap
fn check_registry_npcap() -> Result<bool, anyhow::Error> {
    use winreg::enums::*;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    // Npcap service
    if hklm
        .open_subkey_with_flags(r"SYSTEM\CurrentControlSet\Services\npcap", KEY_READ)
        .is_ok()
    {
        return Ok(true);
    }

    // Npcap uninstall
    for path in &[
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Npcap",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Npcap",
    ] {
        if hklm.open_subkey_with_flags(path, KEY_READ).is_ok() {
            return Ok(true);
        }
    }

    Ok(false)
}

/// Check registry for legacy WinPcap
fn check_registry_winpcap() -> Result<bool, anyhow::Error> {
    use winreg::enums::*;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    for path in &[
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\WinPcapInst",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\WinPcapInst",
    ] {
        if hklm.open_subkey_with_flags(path, KEY_READ).is_ok() {
            return Ok(true);
        }
    }

    Ok(false)
}

/// List available USBPcap capture interfaces.
///
/// USBPcap interfaces may be reported by Npcap with a generic `\Device\NPF_{GUID}`
/// name and a description such as "USBPcap1". We therefore match against both the
/// device name and its description.
pub fn list_usbpcap_interfaces() -> Result<Vec<String>, anyhow::Error> {
    use pcap::Device;

    let all_devices = Device::list().map_err(|e| {
        anyhow::anyhow!(
            "无法获取网络设备列表: {}. 请确认已安装 Npcap (https://npcap.com/#download)，
            安装时勾选 \"WinPcap API-compatible Mode\"。",
            e
        )
    })?;

    let total = all_devices.len();

    // Log all devices for debugging
    for d in &all_devices {
        info!("  pcap device: name={} desc={:?}", d.name, d.desc);
    }

    let usbpcap_devices: Vec<String> = all_devices
        .into_iter()
        .filter(|d| is_usbpcap_device(d))
        .map(|d| d.name)
        .collect();

    info!(
        "Found {} USBPcap interfaces out of {} total devices",
        usbpcap_devices.len(),
        total
    );

    // If pcap didn't report any USBPcap interfaces, the driver might still be
    // present but not enumerated by Npcap (e.g. incompatible mode). Probe the
    // raw device objects and fall back to opening them by name. This works when
    // Npcap is installed but only fails to enumerate USBPcap in Device::list().
    if usbpcap_devices.is_empty() {
        let raw = probe_usbpcap_raw_devices();
        if !raw.is_empty() {
            info!(
                "Npcap did not enumerate USBPcap; falling back to raw device names: {:?}",
                raw
            );
            return Ok(raw);
        }
    }

    Ok(usbpcap_devices)
}

/// Returns true when a pcap device is a USBPcap interface.
fn is_usbpcap_device(d: &pcap::Device) -> bool {
    let name_hit = d.name.to_lowercase().contains("usbpcap");
    let desc_hit = d
        .desc
        .as_ref()
        .map(|s| s.to_lowercase().contains("usbpcap"))
        .unwrap_or(false);
    name_hit || desc_hit
}

/// Probe for the raw USBPcap device objects (\\.\USBPcapN).
/// This does not require Npcap, only that the USBPcap driver is loaded.
pub fn probe_usbpcap_raw_devices() -> Vec<String> {
    let mut found = Vec::new();
    for i in 1..=16 {
        let path = format!(r"\\.\USBPcap{}", i);
        if std::fs::OpenOptions::new().read(true).open(&path).is_ok() {
            found.push(path);
        }
    }
    found
}

/// Get the display name for a USBPcap interface
#[allow(dead_code)]
pub fn usbpcap_interface_display(name: &str) -> String {
    if let Some(num) = name.rsplit(|c: char| !c.is_ascii_digit()).next() {
        format!("USBPcap {} (Root Hub {})", num, num)
    } else {
        name.to_string()
    }
}
