#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod device;
mod capture;
mod audio;
mod commands;

use std::sync::Mutex;
use tauri::Manager;
use capture::engine::CaptureEngine;
use audio::ringbuf::{AudioRingBuffer, AudioRingBufferProducer, AudioRingBufferConsumer};

pub struct CaptureState {
    pub engine: Mutex<CaptureEngine>,
    pub stop_tx: Mutex<Option<std::sync::mpsc::Sender<()>>>,
    /// Audio ring buffer for accumulating captured audio samples.
    /// Producer is cloned to the capture thread; consumer is kept for WAV export.
    pub audio_producer: Mutex<Option<AudioRingBufferProducer>>,
    pub audio_consumer: Mutex<Option<AudioRingBufferConsumer>>,
}

fn main() {
    let log_dir = std::env::temp_dir().join("USBotRT");
    let _ = std::fs::create_dir_all(&log_dir);
    let log_file = std::fs::File::create(log_dir.join("usbotrt.log"))
        .expect("Failed to create log file");
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("usbotrt=info".parse().unwrap())
        )
        .with_writer(std::sync::Mutex::new(log_file))
        .init();

    tracing::info!("USBotRT starting up...");

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|_app| {
            // Initialize audio ring buffer (60 seconds at 48kHz stereo)
            let ringbuf = AudioRingBuffer::with_duration(48000, 2, 60.0);
            let (producer, consumer) = ringbuf.split();
            _app.manage(CaptureState {
                engine: Mutex::new(CaptureEngine::new()),
                stop_tx: Mutex::new(None),
                audio_producer: Mutex::new(Some(producer)),
                audio_consumer: Mutex::new(Some(consumer)),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::enumerate_devices,
            commands::check_dependencies,
            commands::check_admin,
            commands::install_npcap,
            commands::install_usbpcap,
            commands::start_capture,
            commands::stop_capture,
            commands::export_audio,
        ])
        .run(tauri::generate_context!())
        .expect("error while running USBotRT");
}
