use tauri::State;
use serde::Serialize;

use crate::device::model::UsbAudioDevice;
use crate::capture::usbpcap_mgr;
use crate::capture::installer;
use crate::capture::engine::CaptureEngine;

#[derive(Debug, Serialize)]
pub struct DependencyStatus {
    pub usbpcap_installed: bool,
    pub npcap_installed: bool,
    pub interfaces: Vec<String>,
}

// ── Device enumeration ───────────────────────────────────────────

#[tauri::command]
pub fn enumerate_devices() -> Result<Vec<UsbAudioDevice>, String> {
    crate::device::enumeration::enumerate_audio_devices()
        .map_err(|e| format!("Enumeration failed: {}", e))
}

// ── Dependency checks ────────────────────────────────────────────

#[tauri::command]
pub fn check_dependencies() -> DependencyStatus {
    let status = usbpcap_mgr::check_all_dependencies();
    DependencyStatus {
        usbpcap_installed: status.usbpcap_installed,
        npcap_installed: status.npcap_installed,
        interfaces: status.usbpcap_interfaces,
    }
}

#[tauri::command]
pub fn install_npcap() -> Result<String, String> {
    installer::install_npcap_silent()
        .map(|s| format!("{:?}", s))
        .map_err(|e| format!("{}", e))
}

#[tauri::command]
pub fn install_usbpcap() -> Result<String, String> {
    installer::install_usbpcap_silent()
        .map(|s| format!("{:?}", s))
        .map_err(|e| format!("{}", e))
}

// ── Capture control ──────────────────────────────────────────────

#[tauri::command]
pub fn start_capture(
    interface: String,
    bus_number: u8,
    device_address: u8,
    endpoint: Option<u8>,
) -> Result<(), String> {
    tracing::info!(
        "Start capture: iface={} bus={} dev={} ep={:?}",
        interface, bus_number, device_address, endpoint
    );
    // Capture engine setup — will be wired in Phase 5
    Ok(())
}

#[tauri::command]
pub fn stop_capture() -> Result<(), String> {
    tracing::info!("Stop capture requested");
    Ok(())
}

// ── Audio export ─────────────────────────────────────────────────

#[tauri::command]
pub fn export_audio(
    device_name: String,
    output_path: String,
    sample_rate: u32,
    channels: u16,
    bits_per_sample: u16,
) -> Result<String, String> {
    let exporter = crate::audio::export::AudioExporter::new(&output_path);
    let samples: Vec<f32> = vec![0.0; 1024]; // placeholder
    exporter
        .export_samples_to_wav(&samples, sample_rate, channels, bits_per_sample, &device_name)
        .map_err(|e| format!("Export failed: {}", e))
}
