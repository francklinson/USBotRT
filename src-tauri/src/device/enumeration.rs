use rusb::{Context, Device, UsbContext};
use tracing::info;

use super::model::{AudioFormat, AudioFormatType, UsbAudioDevice};

// USB Class codes
const USB_CLASS_AUDIO: u8 = 0x01;
const USB_CLASS_MISC: u8 = 0xEF;

// USB Audio Class descriptor types
const CS_INTERFACE: u8 = 0x24;
#[allow(dead_code)]
const CS_ENDPOINT: u8 = 0x25;

// Audio Interface Subclass codes
#[allow(dead_code)]
const AUDIO_SUBCLASS_UNDEFINED: u8 = 0x00;
const AUDIO_SUBCLASS_AUDIOCONTROL: u8 = 0x01;
const AUDIO_SUBCLASS_AUDIOSTREAMING: u8 = 0x02;

// UAC descriptor subtypes for AudioControl
const AC_HEADER: u8 = 0x01;
const AC_INPUT_TERMINAL: u8 = 0x02;
const AC_OUTPUT_TERMINAL: u8 = 0x03;
#[allow(dead_code)]
const AC_FEATURE_UNIT: u8 = 0x06;

// UAC descriptor subtypes for AudioStreaming
#[allow(dead_code)]
const AS_GENERAL: u8 = 0x01;
const AS_FORMAT_TYPE: u8 = 0x02;

/// Enumerate all USB audio devices currently connected
pub fn enumerate_audio_devices() -> Result<Vec<UsbAudioDevice>, anyhow::Error> {
    let context = Context::new()?;
    let devices = context.devices()?;

    let mut audio_devices = Vec::new();

    for device in devices.iter() {
        let device_desc = match device.device_descriptor() {
            Ok(d) => d,
            Err(_) => continue,
        };

        // Check if this is an audio device by inspecting interfaces
        if !has_audio_interface(&device, &device_desc) {
            continue;
        }

        let audio_device = build_audio_device(&device, &device_desc)?;
        audio_devices.push(audio_device);
    }

    info!("Found {} USB audio devices", audio_devices.len());
    Ok(audio_devices)
}

/// Check if a device has any Audio Class interfaces
fn has_audio_interface<T: UsbContext>(device: &Device<T>, _device_desc: &rusb::DeviceDescriptor) -> bool {
    let config_desc = match device.config_descriptor(0) {
        Ok(c) => c,
        Err(_) => return false,
    };

    for interface in config_desc.interfaces() {
        for desc in interface.descriptors() {
            let class = desc.class_code();
            // Direct audio class or IAD-based composite device
            if class == USB_CLASS_AUDIO || class == USB_CLASS_MISC {
                return true;
            }
            // Also check vendor-specific with audio subclass (common for some devices)
            if class == 0xFF {
                return true; // Could be audio; we'll parse further
            }
        }
    }
    false
}

/// Build a UsbAudioDevice from libusb device info
fn build_audio_device<T: UsbContext>(
    device: &Device<T>,
    device_desc: &rusb::DeviceDescriptor,
) -> Result<UsbAudioDevice, anyhow::Error> {
    let handle = device.open();

    // Read string descriptors
    let manufacturer = handle.as_ref().ok().and_then(|h| {
        device_desc.manufacturer_string_index()
            .and_then(|idx| h.read_string_descriptor_ascii(idx).ok())
    });
    let product = handle.as_ref().ok().and_then(|h| {
        device_desc.product_string_index()
            .and_then(|idx| h.read_string_descriptor_ascii(idx).ok())
    });
    let serial_number = handle.as_ref().ok().and_then(|h| {
        device_desc.serial_number_string_index()
            .and_then(|idx| h.read_string_descriptor_ascii(idx).ok())
    });

    // Parse UAC descriptors for audio capabilities
    let mut audio_caps = AudioCapabilities::default();
    if let Ok(config_desc) = device.config_descriptor(0) {
        audio_caps = parse_uac_descriptors(&config_desc);
    }

    let device_class = device_desc.class_code();
    let usb_version_raw = device_desc.usb_version();
    let usb_version = match (usb_version_raw.0, usb_version_raw.1) {
        (1, 0) => Some("USB 1.0".to_string()),
        (1, 1) => Some("USB 1.1".to_string()),
        (2, 0) => Some("USB 2.0".to_string()),
        (3, 0) => Some("USB 3.0".to_string()),
        (3, 1) => Some("USB 3.1".to_string()),
        (3, 2) => Some("USB 3.2".to_string()),
        _ => None,
    };

    Ok(UsbAudioDevice {
        bus_number: device.bus_number(),
        device_address: device.address(),
        vid: device_desc.vendor_id(),
        pid: device_desc.product_id(),
        manufacturer,
        product,
        serial_number,
        usb_spec_version: usb_version,
        device_class,
        audio_class_version: audio_caps.uac_version,
        input_terminal_types: audio_caps.input_terminals,
        output_terminal_types: audio_caps.output_terminals,
        supported_formats: audio_caps.formats,
        is_connected: true,
        is_streaming: false,
        current_sample_rate: None,
    })
}

/// Parsed USB Audio Class capabilities from descriptors
#[derive(Default)]
struct AudioCapabilities {
    uac_version: Option<String>,
    input_terminals: Vec<String>,
    output_terminals: Vec<String>,
    formats: Vec<AudioFormat>,
}

/// Parse UAC-specific descriptors from a configuration descriptor
fn parse_uac_descriptors(config_desc: &rusb::ConfigDescriptor) -> AudioCapabilities {
    let mut caps = AudioCapabilities::default();

    for interface in config_desc.interfaces() {
        for desc in interface.descriptors() {
            let class = desc.class_code();
            let subclass = desc.sub_class_code();

            // AudioControl interface
            if class == USB_CLASS_AUDIO && subclass == AUDIO_SUBCLASS_AUDIOCONTROL {
                // Parse the extra descriptor data for audio-specific info
                let extra = desc.extra();
                if !extra.is_empty() {
                    parse_audio_control_extra(extra, &mut caps);
                }
            }

            // AudioStreaming interface
            if class == USB_CLASS_AUDIO && subclass == AUDIO_SUBCLASS_AUDIOSTREAMING {
                let extra = desc.extra();
                if !extra.is_empty() {
                    parse_audio_streaming_extra(extra, &mut caps);
                }
            }
        }
    }

    caps
}

/// Parse AudioControl descriptor extra data
fn parse_audio_control_extra(data: &[u8], caps: &mut AudioCapabilities) {
    let mut offset = 0;
    while offset + 2 <= data.len() {
        let length = data[offset] as usize;
        let desc_type = data[offset + 1];

        if length == 0 || offset + length > data.len() {
            break;
        }

        match desc_type {
            CS_INTERFACE => {
                if offset + 3 <= data.len() {
                    let subtype = data[offset + 2];
                    match subtype {
                        AC_HEADER if offset + 5 <= data.len() => {
                            let bcd_adc = u16::from_le_bytes([data[offset + 3], data[offset + 4]]);
                            caps.uac_version = Some(match bcd_adc {
                                0x0100 => "UAC 1.0".to_string(),
                                0x0200 => "UAC 2.0".to_string(),
                                0x0300 => "UAC 3.0".to_string(),
                                v => format!("UAC {}.{}", v >> 8, v & 0xFF),
                            });
                        }
                        AC_INPUT_TERMINAL if offset + 7 <= data.len() => {
                            let term_type = u16::from_le_bytes([data[offset + 3], data[offset + 4]]);
                            caps.input_terminals.push(terminal_type_name(term_type));
                        }
                        AC_OUTPUT_TERMINAL if offset + 7 <= data.len() => {
                            let term_type = u16::from_le_bytes([data[offset + 3], data[offset + 4]]);
                            caps.output_terminals.push(terminal_type_name(term_type));
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        offset += length;
    }
}

/// Parse AudioStreaming descriptor extra data
fn parse_audio_streaming_extra(data: &[u8], caps: &mut AudioCapabilities) {
    let mut offset = 0;
    while offset + 2 <= data.len() {
        let length = data[offset] as usize;
        let desc_type = data[offset + 1];

        if length == 0 || offset + length > data.len() {
            break;
        }

        match desc_type {
            CS_INTERFACE => {
                if offset + 3 <= data.len() {
                    let subtype = data[offset + 2];
                    match subtype {
                        AS_FORMAT_TYPE if offset + 6 <= data.len() => {
                            let format_tag = data[offset + 3];
                            let num_channels = data[offset + 4];
                            let sub_slot_size = data[offset + 5];
                            let bit_resolution = data.get(offset + 6).copied().unwrap_or(sub_slot_size * 8);

                            // Parse sample rates (1 or 3 bytes per rate, starting after bit_resolution)
                            let rate_offset = offset + 7;
                            let mut sample_rates = Vec::new();

                            if rate_offset < offset + length {
                                // Check if it's a continuous range (1-byte format)
                                // For now, extract discrete rates
                                let remaining = &data[rate_offset..offset + length];
                                let rate_count = remaining.len() / 3;
                                for i in 0..rate_count.min(16) {
                                    if i * 3 + 3 <= remaining.len() {
                                        let rate = u32::from_le_bytes([
                                            remaining[i * 3],
                                            remaining[i * 3 + 1],
                                            remaining[i * 3 + 2],
                                            0,
                                        ]);
                                        if rate > 0 {
                                            sample_rates.push(rate);
                                        }
                                    }
                                }
                            }

                            let format_type = match format_tag {
                                0x01 => AudioFormatType::Pcm,
                                0x02 => AudioFormatType::Dsd,
                                0x03 => AudioFormatType::Ac3,
                                0x04 => AudioFormatType::Mpeg,
                                other => AudioFormatType::Unknown(other),
                            };

                            if sample_rates.is_empty() {
                                sample_rates.push(48000); // fallback
                            }

                            caps.formats.push(AudioFormat {
                                format_type,
                                sample_rates,
                                bit_depths: vec![bit_resolution],
                                channel_count: num_channels,
                                sub_slot_size,
                            });
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        offset += length;
    }
}

/// Get human-readable terminal type name
fn terminal_type_name(term_type: u16) -> String {
    match term_type {
        0x0101 => "USB Streaming".to_string(),
        0x0201 => "Microphone".to_string(),
        0x0203 => "Desktop Microphone".to_string(),
        0x0204 => "Personal Microphone".to_string(),
        0x0301 => "Speaker".to_string(),
        0x0302 => "Headphones".to_string(),
        0x0303 => "Desktop Speaker".to_string(),
        0x0601 => "Analog Connector".to_string(),
        0x0603 => "Line Connector".to_string(),
        0x0605 => "S/PDIF".to_string(),
        0x0701 => "USB Undefined".to_string(),
        _ => format!("Terminal(0x{:04X})", term_type),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enumerate_audio_devices_no_panic() {
        // Just verify enumeration doesn't panic
        let _ = enumerate_audio_devices();
    }
}
