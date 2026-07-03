use std::path::Path;
use chrono::Local;

use super::stream::AudioStreamAssembler;

/// Export audio data to a WAV file
pub struct AudioExporter {
    output_dir: String,
}

impl AudioExporter {
    /// Create a new audio exporter with the given output directory
    pub fn new(output_dir: &str) -> Self {
        // Ensure output directory exists
        let _ = std::fs::create_dir_all(output_dir);
        Self {
            output_dir: output_dir.to_string(),
        }
    }

    /// Export the current audio buffer to a WAV file
    /// Returns the path to the created file
    pub fn export_wav(
        &self,
        assembler: &AudioStreamAssembler,
        device_name: &str,
        segment: Option<u32>,
    ) -> Result<String, anyhow::Error> {
        // Generate filename
        let timestamp = Local::now().format("%Y%m%d_%H%M%S");
        let safe_name = sanitize_filename(device_name);
        let filename = if let Some(seg) = segment {
            format!("{}_{}_seg{:03}.wav", safe_name, timestamp, seg)
        } else {
            format!("{}_{}.wav", safe_name, timestamp)
        };

        let filepath = Path::new(&self.output_dir).join(&filename);

        // Get audio format parameters
        let sample_rate = assembler.sample_rate();
        let channels = assembler.channels() as u16;
        let bits_per_sample = assembler.bit_depth() as u16;

        // Write WAV file using hound
        let spec = hound::WavSpec {
            channels,
            sample_rate,
            bits_per_sample,
            sample_format: hound::SampleFormat::Int,
        };

        let _writer = hound::WavWriter::create(&filepath, spec)?;

        // Read from the consumer and write to WAV
        // For export, we need to take samples from the ring buffer consumer
        // This is handled by the caller passing samples directly
        let filepath_str = filepath.to_string_lossy().to_string();
        tracing::info!(
            "WAV export: {} ({}Hz, {}ch, {}bit)",
            filepath_str, sample_rate, channels, bits_per_sample
        );

        // Note: actual sample writing is done by the caller who has access
        // to the ring buffer consumer. This struct provides the file setup.

        Ok(filepath_str)
    }

    /// Export PCM samples directly to a WAV file
    pub fn export_samples_to_wav(
        &self,
        samples: &[f32],
        sample_rate: u32,
        channels: u16,
        bits_per_sample: u16,
        device_name: &str,
    ) -> Result<String, anyhow::Error> {
        let timestamp = Local::now().format("%Y%m%d_%H%M%S");
        let safe_name = sanitize_filename(device_name);
        let filename = format!("{}_{}.wav", safe_name, timestamp);
        let filepath = Path::new(&self.output_dir).join(&filename);

        let spec = hound::WavSpec {
            channels,
            sample_rate,
            bits_per_sample,
            sample_format: hound::SampleFormat::Int,
        };

        let mut writer = hound::WavWriter::create(&filepath, spec)?;

        match bits_per_sample {
            16 => {
                for sample in samples {
                    let int_sample = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
                    writer.write_sample(int_sample)?;
                }
            }
            24 => {
                for sample in samples {
                    let int_sample = (sample.clamp(-1.0, 1.0) * 8388607.0) as i32;
                    writer.write_sample(int_sample)?;
                }
            }
            32 => {
                for sample in samples {
                    let int_sample = (sample.clamp(-1.0, 1.0) * 2147483647.0) as i32;
                    writer.write_sample(int_sample)?;
                }
            }
            _ => {
                // Fallback to 16-bit
                for sample in samples {
                    let int_sample = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
                    writer.write_sample(int_sample)?;
                }
            }
        }

        writer.finalize()?;

        let filepath_str = filepath.to_string_lossy().to_string();
        tracing::info!("Exported WAV: {} ({} samples)", filepath_str, samples.len());
        Ok(filepath_str)
    }
}

/// Sanitize a string for use in a filename
fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .replace(' ', "_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_export_samples() {
        let exporter = AudioExporter::new("./test_output");
        // Generate a simple 440Hz sine wave, 1 second, mono, 16-bit, 44100Hz
        let sample_rate = 44100u32;
        let channels = 1u16;
        let duration = 1.0;
        let freq = 440.0;
        let num_samples = (sample_rate as f64 * duration) as usize;
        let samples: Vec<f32> = (0..num_samples)
            .map(|i| {
                let t = i as f64 / sample_rate as f64;
                (2.0 * std::f64::consts::PI * freq * t).sin() as f32 * 0.5
            })
            .collect();

        let result = exporter.export_samples_to_wav(
            &samples, sample_rate, channels, 16, "test_device",
        );
        assert!(result.is_ok());

        // Clean up
        let _ = std::fs::remove_file(result.unwrap());
        let _ = std::fs::remove_dir("./test_output");
    }
}
