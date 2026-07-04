use std::sync::mpsc;
use tauri::{AppHandle, Emitter, State};
use serde::{Deserialize, Serialize};

use crate::device::model::UsbAudioDevice;
use crate::capture::usbpcap_mgr;
use crate::capture::installer;
use crate::capture::engine::CaptureStats as EngineCaptureStats;
use crate::CaptureState;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PacketSummaryEvent {
    pub no: u64,
    pub time: String,
    pub endpoint: u8,
    pub direction: String,
    pub function: String,
    pub length: u32,
    pub info: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CaptureStatsEvent {
    pub packets: u64,
    pub bytes: u64,
    pub audio_samples: Vec<f32>,
    pub recent_packets: Vec<PacketSummaryEvent>,
}

#[derive(Debug, Serialize)]
pub struct DependencyStatus {
    pub usbpcap_installed: bool,
    pub npcap_installed: bool,
    pub interfaces: Vec<String>,
    pub interface_error: Option<String>,
}

// ── Admin check ─────────────────────────────────────────────────

#[tauri::command]
pub fn check_admin() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
        use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

        unsafe {
            let mut token = HANDLE(std::ptr::null_mut());
            let ok = OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token);
            if ok.is_err() {
                return false;
            }
            let mut elevation: TOKEN_ELEVATION = std::mem::zeroed();
            let mut size = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                Some(&mut elevation as *mut _ as *mut _),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut size,
            );
            let _ = CloseHandle(token);
            ok.is_ok() && elevation.TokenIsElevated != 0
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

// ── Device enumeration ───────────────────────────────────────────

#[tauri::command]
pub fn enumerate_devices() -> Result<Vec<UsbAudioDevice>, String> {
    crate::device::enumeration::enumerate_audio_devices()
        .map_err(|e| format!("{}", e))
}

// ── Dependency checks ────────────────────────────────────────────

#[tauri::command]
pub fn check_dependencies() -> DependencyStatus {
    let status = usbpcap_mgr::check_all_dependencies();
    DependencyStatus {
        usbpcap_installed: status.usbpcap_installed,
        npcap_installed: status.npcap_installed,
        interfaces: status.usbpcap_interfaces.clone(),
        interface_error: status.interface_error.clone(),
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
    app: AppHandle,
    state: State<'_, CaptureState>,
    bus_number: u8,
    device_address: u8,
    endpoint: Option<u8>,
) -> Result<(), String> {
    // Get available USBPcap interfaces
    let status = usbpcap_mgr::check_all_dependencies();

    // Check each dependency individually for clear error messages
    if !status.npcap_installed {
        return Err(
            "Npcap 未安装。\n\n请点击左下角「设置」安装 Npcap 运行时（提供 wpcap.dll）。\n\
            安装时务必勾选「WinPcap API-compatible Mode」。\n\n\
            也可从 https://npcap.com/#download 手动下载。"
                .into(),
        );
    }
    if !status.usbpcap_installed {
        return Err(
            "USBPcap 驱动未安装。\n\n请点击左下角「设置」安装 USBPcap 驱动。\n\
            安装后可能需要重启系统。\n\n\
            也可从 https://github.com/desowin/usbpcap/releases 手动下载。"
                .into(),
        );
    }

    if !check_admin() {
        return Err(
            "需要管理员权限才能打开 USBPcap 抓包设备。\n\n\
            请右键点击 usbotrt.exe → 以管理员身份运行，然后重新尝试抓包。"
                .into(),
        );
    }
    // Surface any enumeration warning (e.g. fallback to raw device names).
    if let Some(err) = &status.interface_error {
        tracing::warn!("USBPcap interface enumeration warning: {}", err);
    }

    // Build the preferred interface name. USBPcapCMD requires raw device names
    // (\\.\USBPcapN), while Npcap enumeration returns \Device\NPF_{GUID} names.
    // Always prefer a raw name matching the bus number — the capture_loop will
    // try all 16 root hubs anyway, but starting with the likely-correct one
    // avoids unnecessary probe delays.
    let interface = format!(r"\\.\USBPcap{}", bus_number.max(1));

    tracing::info!(
        "Starting capture: iface={}, bus={}, dev={}, ep={:?}",
        interface, bus_number, device_address, endpoint
    );

    // Setup channel for stats forwarding
    let (stats_tx, stats_rx) = mpsc::channel::<EngineCaptureStats>();
    let (stop_tx, stop_rx) = mpsc::channel::<()>();

    // Clone the audio ring buffer producer for the capture thread
    let audio_producer = state.audio_producer.lock()
        .map_err(|e| format!("Lock error: {}", e))?
        .take()
        .ok_or("Audio ring buffer producer already taken")?;

    // Spawn event-forwarding thread
    let app_clone = app.clone();
    std::thread::spawn(move || {
        let mut audio_prod = audio_producer;
        loop {
            // Check stop signal
            if stop_rx.try_recv().is_ok() {
                break;
            }
            // Read capture stats
            match stats_rx.recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(engine_stats) => {
                    // Push raw audio samples into the ring buffer for later WAV export
                    if !engine_stats.raw_audio_samples.is_empty() {
                        audio_prod.push_samples(&engine_stats.raw_audio_samples);
                    }
                    let event = CaptureStatsEvent {
                        packets: engine_stats.packets,
                        bytes: engine_stats.bytes,
                        audio_samples: engine_stats.audio_samples,
                        recent_packets: engine_stats
                            .recent_packets
                            .iter()
                            .map(|p| PacketSummaryEvent {
                                no: p.no,
                                time: p.time.clone(),
                                endpoint: p.endpoint,
                                direction: p.direction.clone(),
                                function: p.function.clone(),
                                length: p.length,
                                info: p.info.clone(),
                            })
                            .collect(),
                    };
                    let _ = app_clone.emit("capture-stats", event);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        tracing::info!("Event forwarding thread ended");
    });

    // Start the capture engine
    let mut engine = state.engine.lock().map_err(|e| format!("Lock error: {}", e))?;
    engine
        .start(interface, bus_number, device_address, endpoint, stats_tx)
        .map_err(|e| format!("Failed to start capture: {}", e))?;

    // Store stop signal sender
    *state.stop_tx.lock().map_err(|e| format!("Lock error: {}", e))? = Some(stop_tx);

    Ok(())
}

#[tauri::command]
pub fn stop_capture(state: State<'_, CaptureState>) -> Result<(), String> {
    tracing::info!("Stop capture requested");

    // Send stop signal
    if let Some(tx) = state.stop_tx.lock().map_err(|e| format!("{}", e))?.take() {
        let _ = tx.send(());
    }

    // Stop the engine
    state.engine.lock().map_err(|e| format!("{}", e))?.stop();

    Ok(())
}

// ── Audio export ─────────────────────────────────────────────────

#[tauri::command]
pub fn export_audio(
    state: State<'_, CaptureState>,
    device_name: String,
    output_path: String,
    sample_rate: u32,
    channels: u16,
    bits_per_sample: u16,
) -> Result<String, String> {
    // Drain accumulated audio samples from the ring buffer consumer
    let samples: Vec<f32> = {
        let mut consumer = state.audio_consumer.lock()
            .map_err(|e| format!("Lock error: {}", e))?;
        consumer
            .as_mut()
            .map(|c| c.pop_all())
            .unwrap_or_default()
    };

    if samples.is_empty() {
        return Err("没有捕获到音频数据。请先开始抓包并确保设备正在传输音频。".into());
    }

    let exporter = crate::audio::export::AudioExporter::new(&output_path);
    exporter
        .export_samples_to_wav(&samples, sample_rate, channels, bits_per_sample, &device_name)
        .map_err(|e| format!("{}", e))
}
