use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;
use tracing::{info, warn, error};

use super::packet::parse_usbpcap_packet;
use super::usbpcap_cmd::{find_usbpcap_cmd, UsbpcapCmdCapture};

/// A lightweight summary of a captured USB packet for the UI list.
#[derive(Debug, Clone)]
pub struct PacketSummary {
    pub no: u64,
    pub time: String,
    pub endpoint: u8,
    pub direction: String,
    pub function: String,
    pub length: u32,
    pub info: String,
}

/// Statistics emitted during capture
#[derive(Debug, Clone)]
pub struct CaptureStats {
    pub packets: u64,
    pub bytes: u64,
    pub audio_samples: Vec<f32>,
    pub recent_packets: Vec<PacketSummary>,
    /// Accumulated raw audio samples since last stats tick (for ring buffer)
    pub raw_audio_samples: Vec<f32>,
}

/// Manages the lifecycle of a USBPcap capture session
pub struct CaptureEngine {
    stop_flag: Arc<AtomicBool>,
    stats_tx: Option<mpsc::Sender<CaptureStats>>,
}

impl CaptureEngine {
    pub fn new() -> Self {
        Self {
            stop_flag: Arc::new(AtomicBool::new(false)),
            stats_tx: None,
        }
    }

    /// Start capturing from a USBPcap interface.
    /// `stats_tx` receives periodic capture statistics and audio data.
    pub fn start(
        &mut self,
        interface: String,
        bus_number: u8,
        device_address: u8,
        endpoint: Option<u8>,
        stats_tx: mpsc::Sender<CaptureStats>,
    ) -> Result<(), anyhow::Error> {
        let stop_flag = self.stop_flag.clone();
        self.stop_flag.store(false, Ordering::SeqCst);
        self.stats_tx = Some(stats_tx.clone());

        std::thread::Builder::new()
            .name("usbpcap-capture".to_string())
            .spawn(move || {
                capture_loop(stop_flag, stats_tx, interface, bus_number, device_address, endpoint);
            })?;

        Ok(())
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.stats_tx = None;
        info!("Capture stop requested");
    }

    pub fn is_running(&self) -> bool {
        !self.stop_flag.load(Ordering::SeqCst)
    }
}

impl Default for CaptureEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn capture_loop(
    stop_flag: Arc<AtomicBool>,
    stats_tx: mpsc::Sender<CaptureStats>,
    interface: String,
    bus_number: u8,
    device_address: u8,
    endpoint_filter: Option<u8>,
) {
    // Prefer the USBPcapCMD-based capture path: it sets the root-hub filter
    // and works even when Npcap fails to enumerate USBPcap interfaces.
    if let Some(usbpcap_cmd) = find_usbpcap_cmd() {
        let mut candidates = Vec::new();

        // Only add the supplied interface if it is a raw USBPcap device name
        // (e.g. \\.\USBPcap1). Npcap-style names (\Device\NPF_{GUID}) are NOT
        // usable by USBPcapCMD — skip them and rely on the raw-device probe below.
        if !interface.is_empty() && interface.starts_with(r"\\.\USBPcap") {
            candidates.push(interface.clone());
        } else if !interface.is_empty() && !interface.starts_with(r"\Device\NPF_") {
            // A non-Npcap, non-USBPcap name — add as a fallback attempt.
            candidates.push(interface.clone());
        }

        // Always try the standard raw USBPcap device objects. This does not
        // require Npcap enumeration, only that the USBPcap driver is loaded
        // and we are running with administrator privileges.
        for i in 1..=16 {
            let raw = format!(r"\\.\USBPcap{}", i);
            if !candidates.contains(&raw) {
                candidates.push(raw);
            }
        }

        for iface in candidates {
            if stop_flag.load(Ordering::SeqCst) {
                return;
            }

            match UsbpcapCmdCapture::start(&usbpcap_cmd, &iface, device_address, 65535) {
                Ok(mut cap) => {
                    info!(
                        "USBPcapCMD started on {} (BUS {}, DEV {}), probing for traffic...",
                        iface, bus_number, device_address
                    );

                    // Actively probe for USB traffic. probe_for_packet() reads
                    // from the named pipe to fill the internal buffer.
                    match cap.probe_for_packet(Duration::from_secs(3)) {
                        Ok(true) => {
                            info!("USBPcapCMD capture active on {}", iface);
                            capture_loop_from_reader(
                                stop_flag, stats_tx, &mut cap,
                                bus_number, device_address, endpoint_filter,
                            );
                            let _ = cap.stop();
                            return;
                        }
                        Ok(false) => {
                            warn!("No traffic on {}, trying next USBPcap root hub", iface);
                        }
                        Err(e) => {
                            warn!("Probe error on {}: {}", iface, e);
                        }
                    }
                }
                Err(e) => {
                    warn!("USBPcapCMD failed on {}: {}", iface, e);
                }
            }
        }

        warn!("USBPcapCMD capture failed on all interfaces, falling back to pcap");
    }

    capture_loop_pcap(stop_flag, stats_tx, interface, bus_number, device_address, endpoint_filter);
}

fn capture_loop_from_reader<R: UsbpcapPacketReader>(
    stop_flag: Arc<AtomicBool>,
    stats_tx: mpsc::Sender<CaptureStats>,
    reader: &mut R,
    bus_number: u8,
    device_address: u8,
    endpoint_filter: Option<u8>,
) {
    let mut packet_count: u64 = 0;
    let mut byte_count: u64 = 0;
    let mut audio_buffer: Vec<f32> = Vec::new();
    let mut stats_interval = std::time::Instant::now();

    let mut total_parsed: u64 = 0;
    let mut device_matched: u64 = 0;
    let mut endpoint_matched: u64 = 0;
    let mut isoch_count: u64 = 0;
    let mut sample_count: u64 = 0;
    let mut recent_packets: Vec<PacketSummary> = Vec::new();
    let mut global_packet_no: u64 = 0;

    loop {
        if stop_flag.load(Ordering::SeqCst) {
            info!("Capture loop exiting");
            break;
        }

        match reader.next_packet(Duration::from_millis(100)) {
                    Ok(Some(data)) => {
                        process_packet(
                            &data,
                            bus_number,
                            device_address,
                            endpoint_filter,
                            &mut packet_count,
                            &mut byte_count,
                            &mut audio_buffer,
                            &mut stats_interval,
                            &mut total_parsed,
                            &mut device_matched,
                            &mut endpoint_matched,
                            &mut isoch_count,
                            &mut sample_count,
                            &mut recent_packets,
                            &mut global_packet_no,
                            &stats_tx,
                        );
                    }
            Ok(None) => {
                // USBPcapCMD child exited; no more data expected.
                warn!("Capture reader returned no data (child may have exited)");
                break;
            }
            Err(e) => {
                error!("Capture reader error: {}", e);
                break;
            }
        }
    }
}

fn capture_loop_pcap(
    stop_flag: Arc<AtomicBool>,
    stats_tx: mpsc::Sender<CaptureStats>,
    interface: String,
    bus_number: u8,
    device_address: u8,
    endpoint_filter: Option<u8>,
) {
    use super::packet::DLT_USBPCAP;

    // Build a list of pcap-compatible interface names to try.
    // Npcap device names (\Device\NPF_{GUID}) are preferred; raw USBPcap
    // device names (\\.\USBPcapN) may also work if Npcap can open them.
    let mut pcap_candidates: Vec<String> = Vec::new();
    if !interface.is_empty() {
        pcap_candidates.push(interface.clone());
    }
    // Also try opening raw USBPcap device objects via pcap — some Npcap
    // installations support this.
    for i in 1..=4 {
        let raw = format!(r"\\.\USBPcap{}", i);
        if !pcap_candidates.contains(&raw) {
            pcap_candidates.push(raw);
        }
    }

    let mut cap = None;
    let mut used_name = String::new();
    for name in &pcap_candidates {
        if stop_flag.load(Ordering::SeqCst) {
            return;
        }
        match pcap::Capture::from_device(name.as_str())
            .map(|c| c.promisc(true).snaplen(65535).timeout(100).open())
        {
            Ok(Ok(c)) => {
                cap = Some(c);
                used_name = name.clone();
                break;
            }
            Ok(Err(e)) => {
                warn!("pcap failed to open {}: {}", name, e);
            }
            Err(e) => {
                warn!("pcap: invalid device {}: {}", name, e);
            }
        }
    }

    let mut cap = match cap {
        Some(c) => c,
        None => {
            error!(
                "Failed to open any pcap capture device (tried {} candidates). \
                 Is Npcap installed with WinPcap API-compatible Mode?",
                pcap_candidates.len()
            );
            return;
        }
    };

    info!(
        "Capture started on {} (BUS {}, DEV {}) via pcap",
        used_name, bus_number, device_address
    );

    let mut packet_count: u64 = 0;
    let mut byte_count: u64 = 0;
    let mut audio_buffer: Vec<f32> = Vec::new();
    let mut stats_interval = std::time::Instant::now();

    let mut total_parsed: u64 = 0;
    let mut device_matched: u64 = 0;
    let mut endpoint_matched: u64 = 0;
    let mut isoch_count: u64 = 0;
    let mut sample_count: u64 = 0;
    let mut recent_packets: Vec<PacketSummary> = Vec::new();
    let mut global_packet_no: u64 = 0;

    let datalink = cap.get_datalink();
    let is_usbpcap = datalink == pcap::Linktype(DLT_USBPCAP);

    loop {
        if stop_flag.load(Ordering::SeqCst) {
            info!("Capture loop exiting");
            break;
        }

        match cap.next_packet() {
            Ok(packet) => {
                if !is_usbpcap {
                    continue;
                }
                process_packet(
                    packet.data,
                    bus_number,
                    device_address,
                    endpoint_filter,
                    &mut packet_count,
                    &mut byte_count,
                    &mut audio_buffer,
                    &mut stats_interval,
                    &mut total_parsed,
                    &mut device_matched,
                    &mut endpoint_matched,
                    &mut isoch_count,
                    &mut sample_count,
                    &mut recent_packets,
                    &mut global_packet_no,
                    &stats_tx,
                );
            }
            Err(pcap::Error::TimeoutExpired) => continue,
            Err(e) => {
                error!("Capture error: {}", e);
                break;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn process_packet(
    data: &[u8],
    bus_number: u8,
    device_address: u8,
    endpoint_filter: Option<u8>,
    packet_count: &mut u64,
    byte_count: &mut u64,
    audio_buffer: &mut Vec<f32>,
    stats_interval: &mut std::time::Instant,
    total_parsed: &mut u64,
    device_matched: &mut u64,
    endpoint_matched: &mut u64,
    isoch_count: &mut u64,
    sample_count: &mut u64,
    recent_packets: &mut Vec<PacketSummary>,
    global_packet_no: &mut u64,
    stats_tx: &mpsc::Sender<CaptureStats>,
) {
    match parse_usbpcap_packet(data) {
        Ok(usb_pkt) => {
            *total_parsed += 1;

            // USBPcapCMD is already filtering by --devices, so we do NOT
            // hard-reject packets based on device_address here. The libusb
            // device address may differ from the hardware address seen by
            // USBPcap on Windows (different enumeration paths). Instead we
            // log a diagnostic for the first few mismatches and accept the
            // packet — USBPcapCMD is the authoritative filter.
            if usb_pkt.base.device as u8 != device_address && device_address != 0 {
                if *device_matched <= 3 {
                    warn!(
                        "Device address mismatch: packet dev={} (bus={}), expected dev={} (bus={}). \
                         Accepting anyway — USBPcapCMD --devices handles filtering.",
                        usb_pkt.base.device, usb_pkt.base.bus,
                        device_address, bus_number
                    );
                }
            }
            *device_matched += 1;

            if let Some(ep) = endpoint_filter {
                if (usb_pkt.base.endpoint & 0x0F) != (ep & 0x0F) {
                    return;
                }
            }
            *endpoint_matched += 1;
            *global_packet_no += 1;

            // Count ALL matched packets, not just isochronous ones.
            *packet_count += 1;
            *byte_count += usb_pkt.data.len() as u64;

            let transfer_name = match usb_pkt.transfer_type() {
                Some(super::packet::UrbFunction::Isochronous) => "ISOCH",
                Some(super::packet::UrbFunction::Interrupt) => "INT",
                Some(super::packet::UrbFunction::Control) => "CTL",
                Some(super::packet::UrbFunction::Bulk) => "BULK",
                None => "?",
            };
            let direction = if usb_pkt.base.endpoint & 0x80 != 0 {
                "IN"
            } else {
                "OUT"
            };
            let info = if usb_pkt.is_isochronous() {
                format!("音频数据: {}字节", usb_pkt.data.len())
            } else {
                format!("{} 传输", transfer_name)
            };

            recent_packets.push(PacketSummary {
                no: *global_packet_no,
                time: chrono::Local::now().format("%H:%M:%S%.3f").to_string(),
                endpoint: usb_pkt.base.endpoint,
                direction: direction.to_string(),
                function: transfer_name.to_string(),
                length: usb_pkt.data.len() as u32,
                info,
            });
            // Keep the list bounded so it doesn't grow forever.
            while recent_packets.len() > 50 {
                recent_packets.remove(0);
            }

            if *device_matched <= 5 {
                info!(
                    "Parsed packet: bus={}, dev={}, ep=0x{:02x}, transfer={}, fn=0x{:04x}, data_len={}",
                    usb_pkt.base.bus,
                    usb_pkt.base.device,
                    usb_pkt.base.endpoint,
                    usb_pkt.base.transfer,
                    usb_pkt.base.function,
                    usb_pkt.data.len()
                );
            }

            // Extract audio samples from isochronous packets
            if usb_pkt.is_isochronous() {
                *isoch_count += 1;
                let samples = bytes_to_f32_samples(&usb_pkt.data, 16);
                *sample_count += samples.len() as u64;
                audio_buffer.extend_from_slice(&samples);
            }

            // Send stats to UI at regular intervals, regardless of packet type.
            // This is critical: non-isochronous (control/bulk/interrupt) packets
            // must also trigger UI updates, otherwise the user sees "等待数据中"
            // even when packets are being captured.
            if stats_interval.elapsed().as_millis() >= 500 {
                let raw = std::mem::take(audio_buffer);
                let batch = downsample_for_waveform(&raw, 1200);
                info!(
                    "Capture stats: packets={}, bytes={}, audio_samples={} | diagnostics: parsed={}, dev_match={}, ep_match={}, isoch={}, samples={}",
                    packet_count, byte_count, batch.len(),
                    total_parsed, device_matched, endpoint_matched, isoch_count, sample_count
                );
                let _ = stats_tx.send(CaptureStats {
                    packets: *packet_count,
                    bytes: *byte_count,
                    audio_samples: batch,
                    recent_packets: recent_packets.clone(),
                    raw_audio_samples: raw,
                });
                *packet_count = 0;
                *byte_count = 0;
                *sample_count = 0;
                *stats_interval = std::time::Instant::now();
            }
        }
        Err(e) => {
            warn!("Parse error: {}", e);
        }
    }
}

/// Abstraction over packet sources so the same loop can read from USBPcapCMD or pcap.
trait UsbpcapPacketReader {
    fn next_packet(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, anyhow::Error>;
}

impl UsbpcapPacketReader for UsbpcapCmdCapture {
    fn next_packet(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, anyhow::Error> {
        UsbpcapCmdCapture::next_packet(self, timeout)
    }
}

/// Convert raw isochronous data bytes to normalized f32 samples
fn bytes_to_f32_samples(data: &[u8], bit_depth: u8) -> Vec<f32> {
    let bytes_per_sample = (bit_depth / 8) as usize;
    if bytes_per_sample == 0 || data.len() < bytes_per_sample {
        return Vec::new();
    }
    let count = data.len() / bytes_per_sample;
    let mut samples = Vec::with_capacity(count);
    for i in 0..count {
        let off = i * bytes_per_sample;
        let sample = match bit_depth {
            16 if off + 2 <= data.len() => {
                i16::from_le_bytes([data[off], data[off + 1]]) as f32 / 32768.0
            }
            24 if off + 3 <= data.len() => {
                let sign_ext = if data[off + 2] & 0x80 != 0 { 0xFF } else { 0x00 };
                i32::from_le_bytes([data[off], data[off + 1], data[off + 2], sign_ext]) as f32 / 8388608.0
            }
            _ => continue,
        };
        samples.push(sample.clamp(-1.0, 1.0));
    }
    samples
}

/// Downsample a large sample buffer to a target number of points for waveform display.
/// Uses max-of-bucket to preserve peaks (critical for accurate waveform visualization).
fn downsample_for_waveform(samples: &[f32], target_len: usize) -> Vec<f32> {
    if samples.len() <= target_len {
        return samples.to_vec();
    }
    let bucket_size = samples.len() / target_len;
    if bucket_size <= 1 {
        return samples[..target_len.min(samples.len())].to_vec();
    }
    let mut result = Vec::with_capacity(target_len);
    for i in 0..target_len {
        let start = i * bucket_size;
        let end = ((i + 1) * bucket_size).min(samples.len());
        let peak = samples[start..end]
            .iter()
            .fold(0.0f32, |acc, &s| if s.abs() > acc.abs() { s } else { acc });
        result.push(peak);
    }
    result
}
