use serde::{Deserialize, Serialize};

/// Represents a USB audio device discovered on the bus
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsbAudioDevice {
    // Basic USB identifiers
    pub bus_number: u8,
    pub device_address: u8,
    pub vid: u16,
    pub pid: u16,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub serial_number: Option<String>,

    // USB spec info
    pub usb_spec_version: Option<String>,
    pub device_class: u8,

    // USB Audio Class info
    pub audio_class_version: Option<String>, // "UAC 1.0", "UAC 2.0", "UAC 3.0"
    pub input_terminal_types: Vec<String>,
    pub output_terminal_types: Vec<String>,
    pub supported_formats: Vec<AudioFormat>,

    // Runtime state
    pub is_connected: bool,
    pub is_streaming: bool,
    pub current_sample_rate: Option<u32>,
}

impl UsbAudioDevice {
    #[allow(dead_code)]
    pub fn display_name(&self) -> String {
        let product = self.product.as_deref().unwrap_or("Unknown Device");
        let manufacturer = self.manufacturer.as_deref().unwrap_or("Unknown Vendor");
        format!("{} ({})", product, manufacturer)
    }

    #[allow(dead_code)]
    pub fn identifier(&self) -> String {
        format!("BUS{:02}_DEV{:02}", self.bus_number, self.device_address)
    }
}

/// Audio format capabilities discovered from UAC descriptors
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioFormat {
    pub format_type: AudioFormatType,
    pub sample_rates: Vec<u32>,
    pub bit_depths: Vec<u8>,
    pub channel_count: u8,
    pub sub_slot_size: u8, // bytes per sample slot
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AudioFormatType {
    Pcm,
    Dsd,
    Ac3,
    Mpeg,
    Unknown(u8),
}

impl std::fmt::Display for AudioFormatType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AudioFormatType::Pcm => write!(f, "PCM"),
            AudioFormatType::Dsd => write!(f, "DSD"),
            AudioFormatType::Ac3 => write!(f, "AC-3"),
            AudioFormatType::Mpeg => write!(f, "MPEG"),
            AudioFormatType::Unknown(code) => write!(f, "Unknown(0x{:02X})", code),
        }
    }
}
