// Several packet fields and helpers are reserved for future parsing features.
#![allow(dead_code)]

/// USBPcap link-layer type registered with tcpdump
pub const DLT_USBPCAP: i32 = 249;

/// URB Function codes for transfer types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrbFunction {
    Isochronous = 0,
    Interrupt = 1,
    Control = 2,
    Bulk = 3,
}

impl UrbFunction {
    pub fn from_u16(value: u16) -> Option<Self> {
        match value {
            0 => Some(UrbFunction::Isochronous),
            1 => Some(UrbFunction::Interrupt),
            2 => Some(UrbFunction::Control),
            3 => Some(UrbFunction::Bulk),
            _ => None,
        }
    }
}

/// Data direction (from USBPcap info field bit 0)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Host → Device (OUT)
    HostToDevice = 0,
    /// Device → Host (IN)
    DeviceToHost = 1,
}

impl Direction {
    pub fn from_bit(bit: u8) -> Self {
        if bit & 1 == 0 {
            Direction::HostToDevice
        } else {
            Direction::DeviceToHost
        }
    }
}

/// USBPcap base packet header (27 bytes)
/// Corresponds to USBPCAP_BUFFER_PACKET_HEADER
#[derive(Debug, Clone)]
pub struct UsbpcapPacketHeader {
    /// Total header length including transfer-specific extensions
    pub header_len: u16,
    /// IRP ID (pointer to IRP, for matching request/response)
    pub irp_id: u64,
    /// USBD_STATUS code
    pub status: u32,
    /// URB_FUNCTION (0=isoch, 1=interrupt, 2=control, 3=bulk)
    pub function: u16,
    /// Info flags (bit 0: direction)
    pub info: u8,
    /// Root hub number
    pub bus: u16,
    /// USB device address (16-bit, per Windows)
    pub device: u16,
    /// Endpoint number (LSB) + direction bit (MSB)
    pub endpoint: u8,
    /// Transfer type (mirrors function)
    pub transfer: u8,
    /// Length of transfer data following the header
    pub data_length: u32,
}

/// Isochronous transfer extension header
#[derive(Debug, Clone)]
pub struct UsbpcapIsoHeader {
    pub start_frame: u32,
    pub number_of_packets: u32,
    pub error_count: u32,
    pub packets: Vec<UsbpcapIsoPacket>,
}

/// Individual isochronous packet descriptor
#[derive(Debug, Clone)]
pub struct UsbpcapIsoPacket {
    pub offset: u32,
    pub length: u32,
    pub status: u32,
}

/// Control transfer extension header
#[derive(Debug, Clone)]
pub struct UsbpcapControlHeader {
    pub stage: ControlStage,
}

/// Control transfer stage
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlStage {
    Setup = 0,
    Data = 1,
    Status = 2,
    Complete = 3,
}

impl ControlStage {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(ControlStage::Setup),
            1 => Some(ControlStage::Data),
            2 => Some(ControlStage::Status),
            3 => Some(ControlStage::Complete),
            _ => None,
        }
    }
}

/// A fully parsed USBPcap packet
#[derive(Debug, Clone)]
pub struct UsbpcapPacket {
    pub base: UsbpcapPacketHeader,
    pub control: Option<UsbpcapControlHeader>,
    pub isoch: Option<UsbpcapIsoHeader>,
    /// Raw transfer data payload
    pub data: Vec<u8>,
}

impl UsbpcapPacket {
    /// Get the URB function code of this packet
    pub fn urb_function(&self) -> Option<UrbFunction> {
        UrbFunction::from_u16(self.base.function)
    }

    /// Get the transfer type of this packet (from the `transfer` field)
    pub fn transfer_type(&self) -> Option<UrbFunction> {
        UrbFunction::from_u16(self.base.transfer as u16)
    }

    /// Get the direction of this packet
    pub fn direction(&self) -> Direction {
        Direction::from_bit(self.base.info & 1)
    }

    /// Check if this is an isochronous packet (audio data)
    pub fn is_isochronous(&self) -> bool {
        self.transfer_type() == Some(UrbFunction::Isochronous)
    }

    /// Check if this is an audio input packet (device → host, isochronous)
    pub fn is_audio_input(&self) -> bool {
        self.is_isochronous() && self.direction() == Direction::DeviceToHost
    }

    /// Check if this is an audio output packet (host → device, isochronous)
    pub fn is_audio_output(&self) -> bool {
        self.is_isochronous() && self.direction() == Direction::HostToDevice
    }
}

/// Parse a USBPcap packet from raw bytes
pub fn parse_usbpcap_packet(raw_data: &[u8]) -> Result<UsbpcapPacket, ParseError> {
    if raw_data.len() < 27 {
        return Err(ParseError::TooShort);
    }

    // Parse base header (27 bytes, little-endian)
    let header_len = u16::from_le_bytes([raw_data[0], raw_data[1]]);
    let irp_id = u64::from_le_bytes([
        raw_data[2], raw_data[3], raw_data[4], raw_data[5],
        raw_data[6], raw_data[7], raw_data[8], raw_data[9],
    ]);
    let status = u32::from_le_bytes([raw_data[10], raw_data[11], raw_data[12], raw_data[13]]);
    let function = u16::from_le_bytes([raw_data[14], raw_data[15]]);
    let info = raw_data[16];
    let bus = u16::from_le_bytes([raw_data[17], raw_data[18]]);
    let device = u16::from_le_bytes([raw_data[19], raw_data[20]]);
    let endpoint = raw_data[21];
    let transfer = raw_data[22];
    let data_length = u32::from_le_bytes([raw_data[23], raw_data[24], raw_data[25], raw_data[26]]);

    let base = UsbpcapPacketHeader {
        header_len,
        irp_id,
        status,
        function,
        info,
        bus,
        device,
        endpoint,
        transfer,
        data_length,
    };

    let mut offset: usize = 27;
    let mut control: Option<UsbpcapControlHeader> = None;
    let mut isoch: Option<UsbpcapIsoHeader> = None;

    // The `transfer` field (offset 22) determines the transfer type and
    // thus the transfer-specific header layout, not the `function` field.
    let transfer_type = UrbFunction::from_u16(transfer as u16);

    // Parse transfer-specific extensions
    match transfer_type {
        Some(UrbFunction::Control) => {
            if raw_data.len() > offset {
                control = Some(UsbpcapControlHeader {
                    stage: ControlStage::from_u8(raw_data[offset])
                        .unwrap_or(ControlStage::Complete),
                });
            }
        }
        Some(UrbFunction::Isochronous) => {
            if raw_data.len() >= offset + 12 {
                let start_frame = u32::from_le_bytes([
                    raw_data[offset], raw_data[offset + 1],
                    raw_data[offset + 2], raw_data[offset + 3],
                ]);
                let number_of_packets = u32::from_le_bytes([
                    raw_data[offset + 4], raw_data[offset + 5],
                    raw_data[offset + 6], raw_data[offset + 7],
                ]);
                let error_count = u32::from_le_bytes([
                    raw_data[offset + 8], raw_data[offset + 9],
                    raw_data[offset + 10], raw_data[offset + 11],
                ]);
                offset += 12;

                let packet_count = number_of_packets.min(
                    ((raw_data.len() - offset) / 12) as u32
                );
                let mut packets = Vec::with_capacity(packet_count as usize);

                for _ in 0..packet_count {
                    if offset + 12 > raw_data.len() {
                        break;
                    }
                    let pkt_offset = u32::from_le_bytes([
                        raw_data[offset], raw_data[offset + 1],
                        raw_data[offset + 2], raw_data[offset + 3],
                    ]);
                    let pkt_length = u32::from_le_bytes([
                        raw_data[offset + 4], raw_data[offset + 5],
                        raw_data[offset + 6], raw_data[offset + 7],
                    ]);
                    let pkt_status = u32::from_le_bytes([
                        raw_data[offset + 8], raw_data[offset + 9],
                        raw_data[offset + 10], raw_data[offset + 11],
                    ]);
                    packets.push(UsbpcapIsoPacket {
                        offset: pkt_offset,
                        length: pkt_length,
                        status: pkt_status,
                    });
                    offset += 12;
                }

                isoch = Some(UsbpcapIsoHeader {
                    start_frame,
                    number_of_packets,
                    error_count,
                    packets,
                });
            }
        }
        _ => {
            // Interrupt and Bulk: no additional header
        }
    }

    // Extract transfer data
    let data_start = header_len as usize;
    let data_end = (data_start + data_length as usize).min(raw_data.len());
    let data = if data_start < raw_data.len() {
        raw_data[data_start..data_end].to_vec()
    } else {
        Vec::new()
    };

    Ok(UsbpcapPacket {
        base,
        control,
        isoch,
        data,
    })
}

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("Packet too short for USBPcap header (need at least 27 bytes)")]
    TooShort,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_minimal_packet() {
        // Create minimal 27-byte header with no transfer data
        let mut data = vec![0u8; 27];
        data[0] = 27; // header_len = 27
        data[1] = 0;

        let packet = parse_usbpcap_packet(&data).unwrap();
        assert_eq!(packet.base.header_len, 27);
        assert!(packet.data.is_empty());
    }

    #[test]
    fn test_too_short_packet() {
        let result = parse_usbpcap_packet(&[0u8; 10]);
        assert!(result.is_err());
    }

    #[test]
    fn test_isochronous_packet_identification() {
        let mut data = vec![0u8; 27];
        data[0] = 27; // header_len
        data[14] = 0; // function = 0 (isoch)
        data[15] = 0;
        data[16] = 1; // info bit 0 = 1 (device to host)

        let packet = parse_usbpcap_packet(&data).unwrap();
        assert!(packet.is_isochronous());
        assert!(packet.is_audio_input());
        assert!(!packet.is_audio_output());
    }
}
