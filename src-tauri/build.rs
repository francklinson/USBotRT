fn main() {
    println!("cargo:rustc-check-cfg=cfg(npcap_bundled)");
    println!("cargo:rustc-check-cfg=cfg(usbpcap_bundled)");

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let lib_dir = std::path::Path::new(&manifest_dir).join("lib/x64");
    if lib_dir.exists() {
        println!("cargo:rustc-link-search=native={}", lib_dir.display());
        println!("cargo:rustc-link-lib=wpcap");
        println!("cargo:rustc-link-lib=Packet");
        println!("cargo:rerun-if-changed=lib/x64/");
        println!("cargo:rustc-link-arg=/DELAYLOAD:wpcap.dll");
        println!("cargo:rustc-link-arg=/DELAYLOAD:Packet.dll");
        println!("cargo:rustc-link-arg=delayimp.lib");
    }

    let npcap_path = "assets/npcap-1.88.exe";
    if std::path::Path::new(npcap_path).exists() {
        println!("cargo:rustc-cfg=npcap_bundled");
        println!("cargo:rerun-if-changed={}", npcap_path);
    }

    let usbpcap_present = std::fs::read_dir("assets")
        .map(|entries| {
            entries.filter_map(|e| e.ok()).any(|e| {
                e.file_name().to_string_lossy().starts_with("USBPcapSetup-")
            })
        })
        .unwrap_or(false);

    if usbpcap_present {
        println!("cargo:rustc-cfg=usbpcap_bundled");
        println!("cargo:rerun-if-changed=assets/");
    }

    tauri_build::build();
    // Note: Windows admin manifest is handled by Tauri's app manifest.
    // If requireAdministrator is needed, add it via tauri.conf.json → app → windows → ...
    // or use a separate .manifest file approach.
}
