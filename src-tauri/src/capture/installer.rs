// Installer helpers are reserved for a future settings UI.
#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;
use tracing::{info, error};

// ── USBPcap installer (required, bundled) ──────────────────────────────

/// Bundled USBPcap installer — must be placed in assets/
#[cfg(usbpcap_bundled)]
const USBPCAP_SETUP_BYTES: &[u8] = {
    // Find the USBPcap installer by glob pattern at compile time
    // We hardcode the known filename since we can't glob at compile time
    include_bytes!("../../assets/USBPcapSetup-1.5.4.0.exe")
};

#[cfg(not(usbpcap_bundled))]
const USBPCAP_SETUP_BYTES: &[u8] = &[];

// ── Npcap installer (optional, strongly recommended) ───────────────────

/// Bundled Npcap installer — download from https://npcap.com/#download
#[cfg(npcap_bundled)]
const NPCAP_SETUP_BYTES: &[u8] = include_bytes!("../../assets/npcap-1.88.exe");

#[cfg(not(npcap_bundled))]
const NPCAP_SETUP_BYTES: &[u8] = &[];

// ── Shared types ───────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum InstallStatus {
    AlreadyInstalled,
    InstalledSuccessfully,
    InstallFailed(String),
    NeedsReboot,
    NotChecked,
}

// ── USBPcap helpers ────────────────────────────────────────────────────

pub fn has_bundled_usbpcap() -> bool {
    USBPCAP_SETUP_BYTES.len() > 1024
}

fn extract_usbpcap_installer() -> Result<PathBuf, anyhow::Error> {
    let temp_dir = std::env::temp_dir();
    let installer_path = temp_dir.join("USBPcapSetup.exe");

    if !has_bundled_usbpcap() {
        return Err(anyhow::anyhow!(
            "USBPcap installer not bundled. Download from https://github.com/desowin/usbpcap/releases\n\
            Place USBPcapSetup-*.exe in the assets/ directory and rebuild."
        ));
    }

    info!("Extracting USBPcap installer ({} bytes)", USBPCAP_SETUP_BYTES.len());
    std::fs::write(&installer_path, USBPCAP_SETUP_BYTES)?;
    Ok(installer_path)
}

pub fn install_usbpcap_silent() -> Result<InstallStatus, anyhow::Error> {
    let path = extract_usbpcap_installer()?;
    info!("Running: {} /S", path.display());
    let output = Command::new(&path).arg("/S").spawn()?.wait()?;
    let _ = std::fs::remove_file(&path);

    Ok(if output.success() {
        info!("USBPcap installed successfully");
        InstallStatus::InstalledSuccessfully
    } else {
        let msg = format!("USBPcap exit code: {:?}", output.code());
        error!("{}", msg);
        InstallStatus::InstallFailed(msg)
    })
}

pub fn install_usbpcap_interactive() -> Result<InstallStatus, anyhow::Error> {
    let path = extract_usbpcap_installer()?;
    info!("Running: {} (interactive)", path.display());
    let output = Command::new(&path).spawn()?.wait()?;
    let _ = std::fs::remove_file(&path);

    Ok(if output.success() {
        InstallStatus::InstalledSuccessfully
    } else {
        InstallStatus::InstallFailed(format!("USBPcap exit code: {:?}", output.code()))
    })
}

pub fn open_usbpcap_download_page() -> Result<(), anyhow::Error> {
    Ok(open::that("https://github.com/desowin/usbpcap/releases")?)
}

// ── Npcap helpers ──────────────────────────────────────────────────────

pub fn has_bundled_npcap() -> bool {
    NPCAP_SETUP_BYTES.len() > 1024
}

fn extract_npcap_installer() -> Result<PathBuf, anyhow::Error> {
    let temp_dir = std::env::temp_dir();
    let installer_path = temp_dir.join("NpcapSetup.exe");

    if !has_bundled_npcap() {
        return Err(anyhow::anyhow!(
            "Npcap installer not bundled.\n\
            Download npcap-1.88.exe from https://npcap.com/#download\n\
            Place it in assets/npcap-1.88.exe and rebuild."
        ));
    }

    info!("Extracting Npcap installer ({} bytes)", NPCAP_SETUP_BYTES.len());
    std::fs::write(&installer_path, NPCAP_SETUP_BYTES)?;
    Ok(installer_path)
}

/// Install Npcap silently with WinPcap API-compatible mode.
/// /winpcap_mode=yes is CRITICAL — without it, wpcap.dll is not installed
/// and the pcap crate won't work.
pub fn install_npcap_silent() -> Result<InstallStatus, anyhow::Error> {
    let path = extract_npcap_installer()?;
    info!("Running: {} /S /winpcap_mode=yes", path.display());
    let output = Command::new(&path)
        .arg("/S")
        .arg("/winpcap_mode=yes") // ← REQUIRED for wpcap.dll
        .arg("/loopback_support=yes")
        .spawn()?
        .wait()?;
    let _ = std::fs::remove_file(&path);

    Ok(if output.success() {
        info!("Npcap installed successfully");
        InstallStatus::InstalledSuccessfully
    } else {
        InstallStatus::InstallFailed(format!("Npcap exit code: {:?}", output.code()))
    })
}

pub fn install_npcap_interactive() -> Result<InstallStatus, anyhow::Error> {
    let path = extract_npcap_installer()?;
    info!("Running: {} (interactive)", path.display());
    let output = Command::new(&path).spawn()?.wait()?;
    let _ = std::fs::remove_file(&path);

    Ok(if output.success() {
        InstallStatus::InstalledSuccessfully
    } else {
        InstallStatus::InstallFailed(format!("Npcap exit code: {:?}", output.code()))
    })
}

pub fn open_npcap_download_page() -> Result<(), anyhow::Error> {
    Ok(open::that("https://npcap.com/#download")?)
}

// ── Compatibility alias ────────────────────────────────────────────────

/// Alias for the setup dialog's legacy calls
#[allow(non_snake_case)]
pub fn has_bundled_installer() -> bool {
    has_bundled_usbpcap()
}
