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

    // Provide a custom Windows manifest that requests Administrator privileges.
    // This replaces Tauri's default manifest, so there is no duplicate resource.
    #[cfg(target_os = "windows")]
    {
        use tauri_build::WindowsAttributes;

        let manifest_src = std::path::Path::new("assets/app.manifest");
        let manifest = std::fs::read_to_string(manifest_src)
            .expect("failed to read assets/app.manifest");

        let windows = WindowsAttributes::new().app_manifest(&manifest);
        tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
            .expect("failed to run tauri build");
        println!("cargo:rerun-if-changed={}", manifest_src.display());
    }

    #[cfg(not(target_os = "windows"))]
    {
        tauri_build::build();
    }
}
