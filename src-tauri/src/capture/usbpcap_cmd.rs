use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tracing::{info, warn};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
    WIN32_ERROR,
};
use windows::Win32::Storage::FileSystem::{ReadFile, PIPE_ACCESS_INBOUND};
use windows::Win32::System::IO::{CancelIo, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

use super::packet::DLT_USBPCAP;

static PIPE_COUNTER: AtomicU64 = AtomicU64::new(0);

const ERROR_IO_PENDING: WIN32_ERROR = WIN32_ERROR(997);

/// Reads a pcap stream produced by USBPcapCMD over a Windows named pipe.
pub struct UsbpcapCmdCapture {
    child: Child,
    pipe: NamedPipeReader,
    read_buffer: Vec<u8>,
    packet_header: PcapFileHeader,
}

#[derive(Debug, Clone, Copy)]
enum Endian {
    Little,
    Big,
}

#[derive(Debug, Clone, Copy)]
struct PcapFileHeader {
    endian: Endian,
    snaplen: u32,
    network: u32,
}

impl PcapFileHeader {
    fn parse(buf: &[u8; 24]) -> Result<Self, anyhow::Error> {
        let magic = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        let endian = match magic {
            0xa1b2_c3d4 => Endian::Little,
            0xd4c3_b2a1 => Endian::Big,
            _ => {
                return Err(anyhow::anyhow!(
                    "Invalid pcap magic number: 0x{:08x}.",
                    magic
                ));
            }
        };
        let u32_at = |off: usize| match endian {
            Endian::Little => u32::from_le_bytes([
                buf[off],
                buf[off + 1],
                buf[off + 2],
                buf[off + 3],
            ]),
            Endian::Big => u32::from_be_bytes([
                buf[off],
                buf[off + 1],
                buf[off + 2],
                buf[off + 3],
            ]),
        };
        let network = u32_at(20);
        if network != DLT_USBPCAP as u32 {
            warn!(
                "Unexpected pcap link-type {} (expected USBPcap {})",
                network, DLT_USBPCAP
            );
        }
        Ok(Self {
            endian,
            snaplen: u32_at(16),
            network,
        })
    }
}

impl UsbpcapCmdCapture {
    /// Start USBPcapCMD and capture its pcap output over a named pipe.
    pub fn start(
        usbpcap_cmd: &std::path::Path,
        interface: &str,
        _device_address: u8,
        snaplen: u32,
    ) -> Result<Self, anyhow::Error> {
        let counter = PIPE_COUNTER.fetch_add(1, Ordering::SeqCst);
        let pipe_name = format!("USBotRT_capture_{}_{}", std::process::id(), counter);
        let pipe_path = format!(r"\\.\pipe\{}", pipe_name);

        // Create the named pipe server first so USBPcapCMD can connect immediately.
        let mut pipe = NamedPipeReader::create(&pipe_name)?;

        let mut cmd = Command::new(usbpcap_cmd);
        cmd.arg("-d")
            .arg(interface)
            .arg("-A")
            .arg("-s")
            .arg(snaplen.to_string())
            .arg("-b")
            .arg("1048576")
            .arg("-o")
            .arg(&pipe_path)
            .arg("--inject-descriptors")
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        // NOTE: We deliberately do NOT pass --devices to USBPcapCMD.
        // The libusb device address does not reliably match the hardware
        // USB address that USBPcap sees on Windows. Passing the wrong
        // address causes USBPcapCMD to filter out ALL traffic, including
        // the target device. Instead, we capture all devices on the root
        // hub and let process_packet() handle device identification.
        // See: process_packet() uses a soft address check (log mismatch,
        // don't reject) since the hub-level filter is sufficient.

        info!(
            "Starting USBPcapCMD: {:?} -d {} -A -s {} -b 1048576 -o {}",
            usbpcap_cmd, interface, snaplen, pipe_path
        );

        let mut child = cmd.spawn().map_err(|e| {
            anyhow::anyhow!(
                "Failed to start USBPcapCMD ({}): {}",
                usbpcap_cmd.display(),
                e
            )
        })?;

        // Wait for USBPcapCMD to connect to the named pipe.
        if !pipe.connect(Duration::from_secs(5))? {
            let diag = drain_child_stderr(&mut child);
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow::anyhow!(
                "USBPcapCMD did not connect to {} within 5 seconds. stderr: {}",
                pipe_path,
                diag
            ));
        }

        // Read the 24-byte pcap global header.
        let mut header_buf = [0u8; 24];
        if let Err(e) = pipe.read_exact(&mut header_buf, Duration::from_secs(5)) {
            let diag = drain_child_stderr(&mut child);
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow::anyhow!(
                "Failed to read pcap header from {}: {}. stderr: {}",
                pipe_path,
                e,
                diag
            ));
        }
        let packet_header = PcapFileHeader::parse(&header_buf)?;

        info!(
            "USBPcapCMD stream ready: snaplen={}, network={}",
            packet_header.snaplen, packet_header.network
        );

        Ok(Self {
            child,
            pipe,
            read_buffer: Vec::new(),
            packet_header,
        })
    }

    /// Read the next packet from the USBPcapCMD stream.
    pub fn next_packet(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, anyhow::Error> {
        let deadline = Instant::now() + timeout;

        // Ensure we have the 16-byte pcap packet header.
        self.fill_buffer(16, deadline)?;
        if self.read_buffer.len() < 16 {
            // Timeout waiting for header.
            return Ok(None);
        }

        let incl_len = match self.packet_header.endian {
            Endian::Little => u32::from_le_bytes([
                self.read_buffer[8],
                self.read_buffer[9],
                self.read_buffer[10],
                self.read_buffer[11],
            ]),
            Endian::Big => u32::from_be_bytes([
                self.read_buffer[8],
                self.read_buffer[9],
                self.read_buffer[10],
                self.read_buffer[11],
            ]),
        };

        if incl_len > self.packet_header.snaplen || incl_len > 16_777_216 {
            return Err(anyhow::anyhow!(
                "Invalid pcap packet length: {}",
                incl_len
            ));
        }

        let total_len = 16 + incl_len as usize;
        self.fill_buffer(total_len, deadline)?;
        if self.read_buffer.len() < total_len {
            return Ok(None);
        }

        let data = self.read_buffer[16..total_len].to_vec();
        self.read_buffer.drain(..total_len);
        Ok(Some(data))
    }

    /// Actively read from the pipe to check if any USB packets arrive.
    /// Calls `fill_buffer()` to pull data from the pipe. Returns true once
    /// at least one complete packet header is buffered.
    pub fn probe_for_packet(&mut self, timeout: Duration) -> Result<bool, anyhow::Error> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            self.fill_buffer(16, deadline)?;
            if self.read_buffer.len() >= 16 {
                return Ok(true);
            }
            // Brief sleep to avoid busy-waiting the pipe
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(false)
    }

    /// Stop the USBPcapCMD child process.
    pub fn stop(&mut self) -> Result<(), anyhow::Error> {
        let _ = self.child.kill();
        let _ = self.child.wait();
        Ok(())
    }

    fn fill_buffer(&mut self, needed: usize, deadline: Instant) -> Result<(), anyhow::Error> {
        while self.read_buffer.len() < needed {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Ok(());
            }

            let mut buf = [0u8; 65536];
            match self.pipe.read(&mut buf, remaining.min(Duration::from_millis(100)))? {
                Some(0) => {
                    // Pipe closed.
                    return Ok(());
                }
                Some(n) => self.read_buffer.extend_from_slice(&buf[..n]),
                None => {
                    // Read timed out; check if the child is still alive.
                    if let Some(status) = self.child.try_wait()? {
                        if !status.success() {
                            warn!("USBPcapCMD exited with status: {}", status);
                        }
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }
}

struct NamedPipeReader {
    handle: HANDLE,
    connected: bool,
}

impl NamedPipeReader {
    fn create(pipe_name: &str) -> Result<Self, anyhow::Error> {
        let name_wide: Vec<u16> = format!(r"\\.\pipe\{}", pipe_name)
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        let handle = unsafe {
            CreateNamedPipeW(
                PCWSTR(name_wide.as_ptr()),
                PIPE_ACCESS_INBOUND,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE,
                1,        // max instances
                0,        // out buffer size
                1024 * 1024, // in buffer size
                0,        // default timeout
                None,
            )
        };

        if handle == INVALID_HANDLE_VALUE {
            return Err(anyhow::anyhow!(
                "CreateNamedPipeW failed: {}",
                std::io::Error::last_os_error()
            ));
        }

        Ok(Self {
            handle,
            connected: false,
        })
    }

    fn connect(&mut self, timeout: Duration) -> Result<bool, anyhow::Error> {
        let event = unsafe { CreateEventW(None, true, false, None)? };
        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        overlapped.hEvent = event;

        let result = unsafe { ConnectNamedPipe(self.handle, Some(&mut overlapped)) };

        if result.is_ok() {
            // Client connected synchronously.
            unsafe { CloseHandle(event)?; }
            self.connected = true;
            return Ok(true);
        }

        let err = unsafe { GetLastError() };
        if err != ERROR_IO_PENDING {
            unsafe { CloseHandle(event)?; }
            return Err(anyhow::anyhow!("ConnectNamedPipe failed: {:?}", err));
        }

        let timeout_ms = timeout.as_millis().min(u32::MAX as u128) as u32;
        let wait_result = unsafe { WaitForSingleObject(event, timeout_ms) };
        unsafe { CloseHandle(event)?; };

        match wait_result {
            WAIT_OBJECT_0 => {
                self.connected = true;
                Ok(true)
            }
            WAIT_TIMEOUT => {
                unsafe {
                    let _ = CancelIo(self.handle);
                }
                Ok(false)
            }
            _ => Err(anyhow::anyhow!("WaitForSingleObject failed")),
        }
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> Result<Option<usize>, anyhow::Error> {
        if !self.connected {
            return Ok(None);
        }

        let event = unsafe { CreateEventW(None, true, false, None)? };
        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        overlapped.hEvent = event;
        let mut bytes_read: u32 = 0;

        let result = unsafe {
            ReadFile(
                self.handle,
                Some(buf),
                Some(&mut bytes_read),
                Some(&mut overlapped),
            )
        };

        if result.is_ok() {
            unsafe { CloseHandle(event)?; }
            return Ok(Some(bytes_read as usize));
        }

        let err = unsafe { GetLastError() };
        if err != ERROR_IO_PENDING {
            unsafe { CloseHandle(event)?; }
            return Err(anyhow::anyhow!("ReadFile failed: {:?}", err));
        }

        let timeout_ms = timeout.as_millis().min(u32::MAX as u128) as u32;
        let wait_result = unsafe { WaitForSingleObject(event, timeout_ms) };

        match wait_result {
            WAIT_OBJECT_0 => {
                unsafe {
                    GetOverlappedResult(self.handle, &overlapped, &mut bytes_read, false)?;
                    CloseHandle(event)?;
                }
                Ok(Some(bytes_read as usize))
            }
            WAIT_TIMEOUT => {
                unsafe {
                    let _ = CancelIo(self.handle);
                    CloseHandle(event)?;
                }
                Ok(None)
            }
            _ => {
                unsafe { CloseHandle(event)?; }
                Err(anyhow::anyhow!("WaitForSingleObject failed"))
            }
        }
    }

    fn read_exact(&mut self, buf: &mut [u8], timeout: Duration) -> Result<(), anyhow::Error> {
        let deadline = Instant::now() + timeout;
        let mut read = 0;
        while read < buf.len() {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(anyhow::anyhow!(
                    "Timeout reading from named pipe (read {} of {} bytes)",
                    read,
                    buf.len()
                ));
            }
            match self.read(&mut buf[read..], remaining)? {
                Some(0) => {
                    return Err(anyhow::anyhow!(
                        "Named pipe closed before reading {} bytes",
                        buf.len()
                    ));
                }
                Some(n) => read += n,
                None => continue,
            }
        }
        Ok(())
    }
}

impl Drop for NamedPipeReader {
    fn drop(&mut self) {
        unsafe {
            if self.connected {
                let _ = DisconnectNamedPipe(self.handle);
            }
            let _ = CloseHandle(self.handle);
        }
    }
}

fn drain_child_stderr(child: &mut Child) -> String {
    if let Some(stderr) = child.stderr.as_mut() {
        let mut buf = Vec::new();
        if stderr.read_to_end(&mut buf).is_ok() {
            return String::from_utf8_lossy(&buf).trim().to_string();
        }
    }
    String::new()
}

/// Find the USBPcapCMD executable path.
pub fn find_usbpcap_cmd() -> Option<std::path::PathBuf> {
    let candidates = [
        std::path::PathBuf::from(r"C:\Program Files\USBPcap\USBPcapCMD.exe"),
        std::path::PathBuf::from(r"C:\Program Files (x86)\USBPcap\USBPcapCMD.exe"),
    ];
    candidates.into_iter().find(|p| p.exists())
}
