#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod device;
mod capture;
mod audio;
mod commands;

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
        .invoke_handler(tauri::generate_handler![
            commands::enumerate_devices,
            commands::check_dependencies,
            commands::install_npcap,
            commands::install_usbpcap,
            commands::start_capture,
            commands::stop_capture,
            commands::export_audio,
        ])
        .run(tauri::generate_context!())
        .expect("error while running USBotRT");
}
