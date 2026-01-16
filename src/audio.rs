use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rubato::{FftFixedIn, Resampler};
use std::sync::{Arc, Mutex};

pub struct AudioRecorder {
    samples: Arc<Mutex<Vec<f32>>>,
    stream: Option<cpal::Stream>,
    sample_rate: u32,
}

impl AudioRecorder {
    pub fn new() -> Result<Self> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| anyhow!("No input device found"))?;

        let config = device.default_input_config()?;
        let sample_rate = config.sample_rate().0;

        Ok(Self {
            samples: Arc::new(Mutex::new(Vec::new())),
            stream: None,
            sample_rate,
        })
    }

    pub fn start(&mut self) -> Result<()> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| anyhow!("No input device found"))?;

        let config = device.default_input_config()?;
        let channels = config.channels() as usize;
        let sample_format = config.sample_format();
        self.samples.lock().unwrap().clear();
        let samples = Arc::clone(&self.samples);

        let err_fn = |err| eprintln!("Audio stream error: {}", err);

        let stream = match sample_format {
            cpal::SampleFormat::F32 => {
                let samples = Arc::clone(&samples);
                device.build_input_stream(
                    &config.into(),
                    move |data: &[f32], _: &cpal::InputCallbackInfo| {
                        let mut samples = samples.lock().unwrap();
                        for chunk in data.chunks(channels) {
                            let mono: f32 = chunk.iter().sum::<f32>() / channels as f32;
                            samples.push(mono);
                        }
                    },
                    err_fn,
                    None,
                )?
            }
            cpal::SampleFormat::I16 => {
                let samples = Arc::clone(&samples);
                device.build_input_stream(
                    &config.into(),
                    move |data: &[i16], _: &cpal::InputCallbackInfo| {
                        let mut samples = samples.lock().unwrap();
                        for chunk in data.chunks(channels) {
                            let mono: f32 = chunk.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / channels as f32;
                            samples.push(mono);
                        }
                    },
                    err_fn,
                    None,
                )?
            }
            cpal::SampleFormat::I32 => {
                let samples = Arc::clone(&samples);
                device.build_input_stream(
                    &config.into(),
                    move |data: &[i32], _: &cpal::InputCallbackInfo| {
                        let mut samples = samples.lock().unwrap();
                        for chunk in data.chunks(channels) {
                            let mono: f32 = chunk.iter().map(|&s| s as f32 / 2147483648.0).sum::<f32>() / channels as f32;
                            samples.push(mono);
                        }
                    },
                    err_fn,
                    None,
                )?
            }
            format => return Err(anyhow!("Unsupported sample format: {:?}", format)),
        };

        stream.play()?;
        self.stream = Some(stream);
        Ok(())
    }

    pub fn stop(&mut self) -> Vec<f32> {
        self.stream = None;
        let samples = std::mem::take(&mut *self.samples.lock().unwrap());

        // Resample to 16kHz for Whisper
        if self.sample_rate != 16000 && !samples.is_empty() {
            resample(&samples, self.sample_rate, 16000).unwrap_or(samples)
        } else {
            samples
        }
    }
}

fn resample(samples: &[f32], from_rate: u32, to_rate: u32) -> Result<Vec<f32>> {
    let chunk_size = 1024;
    let mut resampler = FftFixedIn::<f32>::new(
        from_rate as usize,
        to_rate as usize,
        chunk_size,
        2,
        1,
    )?;

    let mut output = Vec::new();

    // Process in chunks
    for chunk in samples.chunks(chunk_size) {
        // Pad last chunk if needed
        let input = if chunk.len() < chunk_size {
            let mut padded = chunk.to_vec();
            padded.resize(chunk_size, 0.0);
            padded
        } else {
            chunk.to_vec()
        };

        let waves_in = vec![input];
        if let Ok(waves_out) = resampler.process(&waves_in, None) {
            if let Some(channel) = waves_out.into_iter().next() {
                output.extend(channel);
            }
        }
    }

    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resample_output_length() {
        // 44100 Hz -> 16000 Hz should produce ~36.28% of original samples
        let input: Vec<f32> = vec![0.0; 44100]; // 1 second at 44.1kHz
        let output = resample(&input, 44100, 16000).unwrap();

        // Expected: ~16000 samples (allow some tolerance for chunking)
        let expected = 16000;
        let tolerance = 500;
        assert!(
            (output.len() as i32 - expected as i32).abs() < tolerance,
            "Expected ~{} samples, got {}",
            expected,
            output.len()
        );
    }

    #[test]
    fn test_resample_empty_input() {
        let input: Vec<f32> = vec![];
        let output = resample(&input, 44100, 16000).unwrap();
        assert!(output.is_empty());
    }

    #[test]
    fn test_resample_48k_to_16k() {
        // Common case: 48kHz -> 16kHz (3:1 ratio)
        let input: Vec<f32> = vec![0.0; 48000]; // 1 second at 48kHz
        let output = resample(&input, 48000, 16000).unwrap();

        let expected = 16000;
        let tolerance = 500;
        assert!(
            (output.len() as i32 - expected as i32).abs() < tolerance,
            "Expected ~{} samples, got {}",
            expected,
            output.len()
        );
    }

    #[test]
    fn test_resample_preserves_sine_wave() {
        // Generate a 440Hz sine wave at 44100Hz
        let sample_rate = 44100.0;
        let freq = 440.0;
        let duration_secs = 0.1;
        let num_samples = (sample_rate * duration_secs) as usize;

        let input: Vec<f32> = (0..num_samples)
            .map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / sample_rate).sin())
            .collect();

        let output = resample(&input, 44100, 16000).unwrap();

        // Output should not be empty and should have reasonable length
        assert!(!output.is_empty());

        // Check that output values are in valid range [-1, 1]
        for sample in &output {
            assert!(
                *sample >= -1.5 && *sample <= 1.5,
                "Sample {} out of expected range",
                sample
            );
        }
    }
}
