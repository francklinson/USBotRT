use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;

/// Thread-safe ring buffer for audio sample data
/// Uses lock-free SPSC (single producer, single consumer) pattern
pub struct AudioRingBuffer {
    buffer: HeapRb<f32>,
}

impl AudioRingBuffer {
    /// Create a new ring buffer with the specified capacity in samples
    pub fn new(capacity_samples: usize) -> Self {
        Self {
            buffer: HeapRb::new(capacity_samples),
        }
    }

    /// Create a new ring buffer for the specified duration
    /// capacity = sample_rate * channels * duration_seconds
    pub fn with_duration(sample_rate: u32, channels: u8, duration_secs: f64) -> Self {
        let capacity = (sample_rate as f64 * channels as f64 * duration_secs) as usize;
        Self::new(capacity.max(1024)) // minimum 1024 samples
    }

    /// Split the buffer into producer and consumer halves
    pub fn split(self) -> (AudioRingBufferProducer, AudioRingBufferConsumer) {
        let (prod, cons) = self.buffer.split();
        (AudioRingBufferProducer { inner: prod }, AudioRingBufferConsumer { inner: cons })
    }
}

/// Producer side — capture thread writes audio samples here
pub struct AudioRingBufferProducer {
    inner: ringbuf::HeapProd<f32>,
}

impl AudioRingBufferProducer {
    /// Push a slice of audio samples into the buffer
    /// Returns the number of samples actually written (may be less than input)
    pub fn push_samples(&mut self, samples: &[f32]) -> usize {
        self.inner.push_slice(samples)
    }

    /// Push interleaved PCM bytes as normalized f32 samples
    /// bit_depth: 16, 24, or 32
    pub fn push_pcm_bytes(&mut self, bytes: &[u8], bit_depth: u8, _channels: u8) -> usize {
        let bytes_per_sample = (bit_depth / 8) as usize;
        let total_samples = bytes.len() / bytes_per_sample;
        let mut written = 0;

        for i in 0..total_samples {
            let offset = i * bytes_per_sample;
            let sample = match bit_depth {
                16 => {
                    if offset + 2 <= bytes.len() {
                        let raw = i16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
                        raw as f32 / 32768.0
                    } else {
                        continue;
                    }
                }
                24 => {
                    if offset + 3 <= bytes.len() {
                        let raw = i32::from_le_bytes([
                            bytes[offset],
                            bytes[offset + 1],
                            bytes[offset + 2],
                            if bytes[offset + 2] & 0x80 != 0 { 0xFF } else { 0x00 },
                        ]);
                        raw as f32 / 8388608.0
                    } else {
                        continue;
                    }
                }
                32 => {
                    if offset + 4 <= bytes.len() {
                        let raw = i32::from_le_bytes([
                            bytes[offset],
                            bytes[offset + 1],
                            bytes[offset + 2],
                            bytes[offset + 3],
                        ]);
                        raw as f32 / 2147483648.0
                    } else {
                        continue;
                    }
                }
                _ => continue,
            };
            if self.inner.try_push(sample).is_ok() {
                written += 1;
            } else {
                break; // buffer full
            }
        }
        written
    }

    /// Number of free slots in the buffer
    pub fn free_len(&self) -> usize {
        self.inner.vacant_len()
    }

    /// Total buffer capacity
    pub fn capacity(&self) -> usize {
        self.inner.capacity().get()
    }
}

/// Consumer side — GUI thread reads samples for waveform display,
/// and storage thread reads samples for WAV export
pub struct AudioRingBufferConsumer {
    inner: ringbuf::HeapCons<f32>,
}

impl AudioRingBufferConsumer {
    /// Pop samples from the buffer into the provided slice
    /// Returns number of samples actually read
    pub fn pop_samples(&mut self, output: &mut [f32]) -> usize {
        self.inner.pop_slice(output)
    }

    /// Pop all available samples into a Vec
    pub fn pop_all(&mut self) -> Vec<f32> {
        let mut result = Vec::with_capacity(self.occupied_len());
        while let Some(sample) = self.inner.try_pop() {
            result.push(sample);
        }
        result
    }

    /// Number of samples available to read
    pub fn occupied_len(&self) -> usize {
        self.inner.occupied_len()
    }

    /// Get a snapshot copy of currently buffered data for export
    pub fn snapshot(&mut self) -> Vec<f32> {
        self.pop_all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_push_pop() {
        let rb = AudioRingBuffer::new(1024);
        let (mut prod, mut cons) = rb.split();

        let samples: Vec<f32> = (0..100).map(|i| i as f32).collect();
        let written = prod.push_samples(&samples);
        assert_eq!(written, 100);

        let mut output = vec![0.0f32; 100];
        let read = cons.pop_samples(&mut output);
        assert_eq!(read, 100);
        assert_eq!(&output, &samples);
    }

    #[test]
    fn test_pcm16_push() {
        let rb = AudioRingBuffer::new(1024);
        let (mut prod, _cons) = rb.split();

        // Two 16-bit samples: 0x0000 (0.0) and 0x7FFF (~1.0)
        let pcm_bytes = vec![0x00, 0x00, 0xFF, 0x7F];
        let written = prod.push_pcm_bytes(&pcm_bytes, 16, 2);
        assert_eq!(written, 2);
    }
}
