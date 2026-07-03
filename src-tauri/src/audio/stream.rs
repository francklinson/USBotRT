use super::ringbuf::{AudioRingBuffer, AudioRingBufferProducer, AudioRingBufferConsumer};
use crate::device::model::AudioFormat;

/// Manages audio stream reassembly from isochronous USB packets
pub struct AudioStreamAssembler {
    /// Format parameters detected from UAC descriptors
    pub format: AudioFormat,
    /// Ring buffer for incoming audio data
    producer: Option<AudioRingBufferProducer>,
    consumer: Option<AudioRingBufferConsumer>,
    /// Total samples written since capture started
    total_samples_written: u64,
    /// Sequence number for detecting dropped packets
    last_frame_number: Option<u32>,
    /// Packet loss counter
    dropped_packets: u64,
}

impl AudioStreamAssembler {
    /// Create a new stream assembler for the given audio format
    pub fn new(format: AudioFormat) -> Self {
        // Create ring buffer for 60 seconds of audio
        let sample_rate = format.sample_rates.first().copied().unwrap_or(48000);
        let channels = format.channel_count;
        let ringbuf = AudioRingBuffer::with_duration(sample_rate, channels, 60.0);
        let (producer, consumer) = ringbuf.split();

        Self {
            format,
            producer: Some(producer),
            consumer: Some(consumer),
            total_samples_written: 0,
            last_frame_number: None,
            dropped_packets: 0,
        }
    }

    /// Push isochronous packet data into the audio stream buffer
    /// `data` is raw PCM bytes from the USB isochronous transfer payload
    /// `frame_number` is the USB frame number for packet loss detection
    pub fn push_packet_data(&mut self, data: &[u8], frame_number: u32) -> usize {
        // Detect packet loss by frame number gaps
        if let Some(last_frame) = self.last_frame_number {
            let expected_frame = last_frame.wrapping_add(1);
            let gap = frame_number.wrapping_sub(expected_frame) as u32;
            if gap > 0 && gap < 1000 {
                // Gap detected — mark dropped packets
                self.dropped_packets += gap as u64;
            }
        }
        self.last_frame_number = Some(frame_number);

        let bit_depth = self.format.bit_depths.first().copied().unwrap_or(16);
        let channels = self.format.channel_count;

        let written = if let Some(ref mut prod) = self.producer {
            prod.push_pcm_bytes(data, bit_depth, channels)
        } else {
            0
        };

        self.total_samples_written += written as u64;
        written
    }

    /// Get the consumer side of the ring buffer (for export/waveform)
    pub fn take_consumer(&mut self) -> Option<AudioRingBufferConsumer> {
        self.consumer.take()
    }

    /// Get the producer side of the ring buffer
    pub fn take_producer(&mut self) -> Option<AudioRingBufferProducer> {
        self.producer.take()
    }

    /// Total dropped packets since capture start
    pub fn dropped_packets(&self) -> u64 {
        self.dropped_packets
    }

    /// Total samples written since capture start
    pub fn total_samples(&self) -> u64 {
        self.total_samples_written
    }

    /// Get the effective sample rate
    pub fn sample_rate(&self) -> u32 {
        self.format.sample_rates.first().copied().unwrap_or(48000)
    }

    /// Get the channel count
    pub fn channels(&self) -> u8 {
        self.format.channel_count
    }

    /// Get the bit depth
    pub fn bit_depth(&self) -> u8 {
        self.format.bit_depths.first().copied().unwrap_or(16)
    }
}
