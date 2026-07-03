use tracing::info;

/// Combined dependency status returned at startup
#[derive(Debug, Clone)]
pub struct DependencyStatus {
    pub usbpcap_installed: bool,
    pub npcap_installed: bool,
    pub usbpcap_interfaces: Vec<String>,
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
    let usbpcap_interfaces = if usbpcap_installed && npcap_installed {
        list_usbpcap_interfaces().unwrap_or_default()
    } else {
        Vec::new()
    };

    DependencyStatus {
        usbpcap_installed,
        npcap_installed,
        usbpcap_interfaces,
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

/// List available USBPcap capture interfaces
pub fn list_usbpcap_interfaces() -> Result<Vec<String>, anyhow::Error> {
    use pcap::Device;

    let devices = Device::list()?;
    let usbpcap_devices: Vec<String> = devices
        .into_iter()
        .filter(|d| d.name.contains("USBPcap") || d.name.contains("usbpcap"))
        .map(|d| d.name)
        .collect();

    info!("Found {} USBPcap interfaces", usbpcap_devices.len());
    Ok(usbpcap_devices)
}

/// Get the display name for a USBPcap interface
pub fn usbpcap_interface_display(name: &str) -> String {
    if let Some(num) = name.rsplit(|c: char| !c.is_ascii_digit()).next() {
        format!("USBPcap {} (Root Hub {})", num, num)
    } else {
        name.to_string()
    }
}
