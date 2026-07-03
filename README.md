# USBotRT — USB Audio Real-Time Monitor

A Rust GUI tool for monitoring USB audio devices and capturing USB bus-level audio data via USBPcap.

## Features

- **USB Audio Device Enumeration** — discovers connected USB audio devices and displays their UAC descriptors
- **USBPcap-based Capture** — captures USB Request Blocks (URBs) at the kernel level for bit-perfect audio
- **Audio Stream Reconstruction** — reassembles isochronous transfer data into continuous PCM audio streams  
- **Real-time Waveform Preview** — displays live audio waveform and level meters
- **WAV Export** — exports captured audio to standard WAV files with correct RIFF headers
- **Guided Setup Wizard** — walks users through installing all required dependencies

## End-User Requirements

The application requires two components to be installed on Windows:

### 1. Npcap Runtime (provides `wpcap.dll`)

Npcap is the packet capture library used to read USB capture data.

- **Download:** https://npcap.com/#download
- **Silent install:** `npcap-1.88.exe /S /winpcap_mode=yes`
- **IMPORTANT:** The `WinPcap API-compatible Mode` MUST be enabled (provides `wpcap.dll`)
- No reboot required

### 2. USBPcap Driver (`USBPcap.sys`)

USBPcap is a kernel-level USB filter driver that intercepts USB Request Blocks.

- **Download:** https://github.com/desowin/usbpcap/releases
- **Silent install:** `USBPcapSetup.exe /S`
- Administrator privileges required
- A system reboot may be required for the driver to activate

> **The setup wizard built into the app will check for both dependencies and guide you through installation.**

## Developer Build

### Prerequisites
- Rust 1.75+ (edition 2021)
- Npcap SDK import libraries (bundled in `lib/x64/`)

### Setup

```bash
# 1. Clone
git clone <repo-url>
cd USBotRT

# 2. Place Npcap installer in assets/ (for bundling)
#    Download from: https://npcap.com/dist/npcap-1.88.exe
#    Save as: assets/npcap-1.88.exe

# 3. Place USBPcap installer in assets/ (for bundling)
#    Download from: https://github.com/desowin/usbpcap/releases
#    Save as: assets/USBPcapSetup-<version>.exe

# 4. Build
cargo build --release
```

The `build.rs` script automatically:
- Links against bundled Npcap SDK `.lib` files in `lib/x64/`
- Detects bundled installers and enables them via cfg flags
- Embeds Windows resources (icon, admin manifest)

### Build Output

| Build | Path |
|---|---|
| Debug | `target/debug/usbotrt.exe` |
| Release | `target/release/usbotrt.exe` |

## Architecture

```
GUI (egui/eframe)
  ├── Device Monitor (rusb, tokio task, 2s poll)
  ├── Capture Engine (pcap via Npcap, std::thread)
  ├── Audio Stream (ringbuf SPSC, PCM reassembly)
  └── Storage (hound, WAV encoding)
```

### Key Crates

| Crate | Purpose |
|---|---|
| `egui` + `eframe` | Immediate-mode GUI |
| `rusb` | USB device enumeration & UAC descriptor parsing |
| `pcap` | USBPcap packet capture (via Npcap wpcap.dll) |
| `hound` | WAV file encoding |
| `ringbuf` | Lock-free SPSC audio buffer |
| `tokio` | Async runtime for device monitoring |

## License

MIT
