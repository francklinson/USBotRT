use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use tracing::{info, warn, error};

use super::packet::{parse_usbpcap_packet, DLT_USBPCAP};

/// Statistics emitted during capture
#[derive(Debug, Clone)]
pub struct CaptureStats {
    pub packets: u64,
    pub bytes: u64,
    pub audio_samples: Vec<f32>,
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
    let mut cap = match pcap::Capture::from_device(interface.as_str())
        .unwrap()
        .promisc(true)
        .snaplen(65535)
        .timeout(100)
        .open()
    {
        Ok(c) => c,
        Err(e) => {
            error!("Failed to open capture device: {}", e);
            return;
        }
    };

    info!(
        "Capture started on {} (BUS {}, DEV {})",
        interface, bus_number, device_address
    );

    let mut packet_count: u64 = 0;
    let mut byte_count: u64 = 0;
    let mut stats_interval = std::time::Instant::now();

    let datalink = cap.get_datalink();
    let is_usbpcap = datalink == pcap::Linktype(DLT_USBPCAP);

    loop {
        if stop_flag.load(Ordering::SeqCst) {
            info!("Capture loop exiting");
            break;
        }

        match cap.next_packet() {
            Ok(packet) => {
                let data = packet.data;

                if !is_usbpcap {
                    continue;
                }

                match parse_usbpcap_packet(data) {
                    Ok(usb_pkt) => {
                        if usb_pkt.base.bus as u8 != bus_number
                            || usb_pkt.base.device as u8 != device_address
                        {
                            continue;
                        }

                        if let Some(ep) = endpoint_filter {
                            if (usb_pkt.base.endpoint & 0x0F) != (ep & 0x0F) {
                                continue;
                            }
                        }

                        if !usb_pkt.is_isochronous() {
                            continue;
                        }

                        packet_count += 1;
                        byte_count += usb_pkt.data.len() as u64;

                        // Convert raw bytes to f32 samples for audio preview
                        let audio_samples = bytes_to_f32_samples(&usb_pkt.data, 16);

                        if stats_interval.elapsed().as_millis() >= 500 {
                            let _ = stats_tx.send(CaptureStats {
                                packets: packet_count,
                                bytes: byte_count,
                                audio_samples,
                            });
                            packet_count = 0;
                            byte_count = 0;
                            stats_interval = std::time::Instant::now();
                        }
                    }
                    Err(e) => {
                        warn!("Parse error: {}", e);
                    }
                }
            }
            Err(pcap::Error::TimeoutExpired) => continue,
            Err(e) => {
                error!("Capture error: {}", e);
                break;
            }
        }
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
