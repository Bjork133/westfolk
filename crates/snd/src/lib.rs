//! Процедурный звук: рецепт из ключа, синтез в PCM и воспроизведение.
//!
//! Синтез — чистая функция: один рецепт всегда даёт один и тот же буфер.
//! Петля длиной восемь долей, поэтому шов не слышен.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use westfolk_core::SoundRecipe;

pub const SAMPLE_RATE: u32 = 48_000;

/// Рисунки арпеджио: индексы ступеней лада по восьмым долям.
const ARP_PATTERNS: [[usize; 8]; 4] = [
    [0, 2, 4, 2, 1, 3, 2, 0],
    [0, 1, 2, 3, 4, 3, 2, 1],
    [4, 2, 0, 2, 4, 2, 0, 2],
    [0, 4, 2, 3, 1, 4, 2, 0],
];

fn osc(waveform: u8, phase: f32) -> f32 {
    match waveform {
        1 => 2.0 * phase - 1.0,
        2 => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        3 => 4.0 * (phase - 0.5).abs() - 1.0,
        _ => (phase * std::f32::consts::TAU).sin(),
    }
}

fn noise_at(index: usize) -> f32 {
    let mut x = (index as u64) ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x >> 33;
    x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x ^= x >> 33;
    ((x >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
}

/// Рендер петли: стерео, интерлив, 48 кГц по умолчанию.
pub fn render(recipe: &SoundRecipe, sample_rate: u32) -> Vec<f32> {
    let sr = sample_rate as f32;
    let beat = 60.0 / recipe.tempo_bpm;
    let step_secs = beat / 2.0;
    let steps = 16usize;
    let total = (beat * 8.0 * sr).round() as usize;
    let mut mono = vec![0.0f32; total];

    let pattern = ARP_PATTERNS[(recipe.arp as usize).min(ARP_PATTERNS.len() - 1)];
    for step_index in 0..steps {
        let start = (step_index as f32 * step_secs * sr) as usize;
        let length = (step_secs * sr) as usize;

        let degree = pattern[step_index % pattern.len()];
        let semitones = recipe.semitones(degree) + 12;
        let frequency = recipe.root_hz * 2f32.powf(f32::from(semitones) / 12.0);
        for offset in 0..length {
            let envelope = (-(offset as f32) / (length as f32 * 0.28)).exp();
            let phase = (offset as f32 * frequency / sr).fract();
            mono[(start + offset).min(total - 1)] += osc(recipe.waveform, phase) * envelope * 0.22;
        }

        if step_index % 2 == 0 {
            let bass_frequency = recipe.root_hz;
            for offset in 0..length * 2 {
                let index = start + offset;
                if index >= total {
                    break;
                }
                let envelope = (-(offset as f32) / (length as f32 * 0.9)).exp();
                let phase = (offset as f32 * bass_frequency / sr).fract();
                mono[index] += osc(1, phase) * envelope * 0.20;
            }
        }

        if step_index % 2 == 1 && recipe.noise > 0.01 {
            for offset in 0..length {
                let index = start + offset;
                if index >= total {
                    break;
                }
                let envelope = (-(offset as f32) / (length as f32 * 0.12)).exp();
                mono[index] += noise_at(index) * envelope * recipe.noise * 0.12;
            }
        }
    }

    for (index, sample) in mono.iter_mut().enumerate() {
        let t = index as f32 / sr;
        let pad = ((t * recipe.root_hz * 2.0 * std::f32::consts::TAU).sin()
            + (t * recipe.root_hz * 3.0 * std::f32::consts::TAU).sin())
            * 0.5;
        let slow = 0.7 + 0.3 * (t * 0.12 * std::f32::consts::TAU).sin();
        *sample += pad * recipe.pad * slow * 0.16;
    }

    let cutoff = 0.02 + recipe.brightness * 0.5;
    let mut filtered = 0.0;
    for sample in &mut mono {
        filtered += (*sample - filtered) * cutoff;
        *sample = filtered.tanh() * 0.9;
    }

    // Выравниваем громкость: один и тот же пик у всех звуков мира.
    let peak = mono
        .iter()
        .fold(0.0f32, |acc, sample| acc.max(sample.abs()));
    if peak > 0.0001 {
        let gain = 0.85 / peak;
        for sample in &mut mono {
            *sample = (*sample * gain).clamp(-1.0, 1.0);
        }
    }

    let mut stereo = Vec::with_capacity(total * 2);
    for sample in &mono {
        stereo.push(*sample);
        stereo.push(*sample);
    }
    stereo
}

/// Пики для волновой дорожки: по одному значению на бакет.
pub fn peaks(samples: &[f32], buckets: usize) -> Vec<f32> {
    let frames = samples.len() / 2;
    if frames == 0 || buckets == 0 {
        return Vec::new();
    }
    let per_bucket = frames.div_ceil(buckets);
    let mut result = Vec::with_capacity(buckets);
    for bucket in 0..buckets {
        let start = bucket * per_bucket;
        let end = ((bucket + 1) * per_bucket).min(frames);
        let mut peak = 0.0f32;
        for frame in start..end {
            peak = peak.max(samples[frame * 2].abs());
        }
        result.push(peak);
    }
    result
}

/// Пишет стерео-буфер в WAV 16 бит. Нужно экспорту и примеру.
pub fn write_wav(path: &std::path::Path, samples: &[f32], sample_rate: u32) -> std::io::Result<()> {
    use std::io::Write;

    let channels: u16 = 2;
    let bits: u16 = 16;
    let data_len = (samples.len() * 2) as u32;
    let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);

    file.write_all(b"RIFF")?;
    file.write_all(&(36 + data_len).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&channels.to_le_bytes())?;
    file.write_all(&sample_rate.to_le_bytes())?;
    file.write_all(&(sample_rate * u32::from(channels) * u32::from(bits) / 8).to_le_bytes())?;
    file.write_all(&(channels * bits / 8).to_le_bytes())?;
    file.write_all(&bits.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data_len.to_le_bytes())?;

    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        file.write_all(&value.to_le_bytes())?;
    }
    file.flush()
}

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("нет устройства вывода звука")]
    NoDevice,
    #[error("ошибка звука: {0}")]
    Cpal(#[from] cpal::Error),
    #[error("формат сэмплов {0:?} не поддерживается")]
    UnsupportedFormat(cpal::SampleFormat),
}

struct Shared {
    buffer: Arc<Vec<f32>>,
    cursor: usize,
    playing: bool,
    volume: f32,
}

/// Воспроизведение одной петли с громкостью. Живёт столько же, сколько приложение.
pub struct Engine {
    _stream: cpal::Stream,
    shared: Arc<Mutex<Shared>>,
}

impl Engine {
    pub fn new() -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or(AudioError::NoDevice)?;
        let supported = device.default_output_config()?;
        let sample_format = supported.sample_format();
        let config = supported.config();
        let channels = config.channels as usize;

        let shared = Arc::new(Mutex::new(Shared {
            buffer: Arc::new(Vec::new()),
            cursor: 0,
            playing: false,
            volume: 0.7,
        }));

        let stream = match sample_format {
            cpal::SampleFormat::F32 => build_stream::<f32>(&device, &config, &shared, channels)?,
            cpal::SampleFormat::I16 => build_stream::<i16>(&device, &config, &shared, channels)?,
            cpal::SampleFormat::U16 => build_stream::<u16>(&device, &config, &shared, channels)?,
            other => return Err(AudioError::UnsupportedFormat(other)),
        };
        stream.play()?;

        Ok(Self {
            _stream: stream,
            shared,
        })
    }

    pub fn play(&self, buffer: Arc<Vec<f32>>) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.buffer = buffer;
            shared.cursor = 0;
            shared.playing = true;
        }
    }

    pub fn stop(&self) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.playing = false;
        }
    }

    pub fn set_volume(&self, volume: f32) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.volume = volume.clamp(0.0, 1.0);
        }
    }

    pub fn is_playing(&self) -> bool {
        self.shared
            .lock()
            .map(|shared| shared.playing)
            .unwrap_or(false)
    }
}

fn build_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    shared: &Arc<Mutex<Shared>>,
    channels: usize,
) -> Result<cpal::Stream, AudioError>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let shared = Arc::clone(shared);
    let stream = device.build_output_stream(
        *config,
        move |data: &mut [T], _info: &cpal::OutputCallbackInfo| {
            let Ok(mut shared) = shared.lock() else {
                return;
            };
            let frames = shared.buffer.len() / 2;
            for frame in data.chunks_mut(channels) {
                let (left, right) = if shared.playing && frames > 0 {
                    let index = shared.cursor % frames;
                    let left = shared.buffer[index * 2] * shared.volume;
                    let right = shared.buffer[index * 2 + 1] * shared.volume;
                    shared.cursor = (shared.cursor + 1) % frames;
                    (left, right)
                } else {
                    (0.0, 0.0)
                };
                for (channel, sample) in frame.iter_mut().enumerate() {
                    let value = if channel == 0 { left } else { right };
                    *sample = T::from_sample(value);
                }
            }
        },
        |err| eprintln!("westfolk: звук: {err}"),
        None,
    )?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use westfolk_core::{WorldSeed, author_key, sound_key};

    fn recipe(ticket: u64) -> SoundRecipe {
        let author = author_key(&WorldSeed::from_phrase("звук"), ticket);
        SoundRecipe::from_key(&sound_key(&author, 0, 0))
    }

    #[test]
    fn render_is_deterministic_and_audible() {
        let recipe = recipe(3);
        let first = render(&recipe, SAMPLE_RATE);
        let second = render(&recipe, SAMPLE_RATE);
        assert_eq!(first, second, "синтез должен быть детерминированным");
        assert!(!first.is_empty());
        let peak = first
            .iter()
            .fold(0.0f32, |acc, sample| acc.max(sample.abs()));
        assert!(peak > 0.05, "звук почти тишина: пик {peak}");
        assert!(peak <= 1.0, "звук клиппит: пик {peak}");
    }

    #[test]
    fn loop_length_follows_tempo() {
        let recipe = recipe(5);
        let samples = render(&recipe, SAMPLE_RATE);
        let expected = (recipe.loop_secs() * SAMPLE_RATE as f32).round() as usize;
        assert_eq!(samples.len(), expected * 2);
    }

    #[test]
    fn engine_opens_and_toggles_playback() {
        let Ok(engine) = Engine::new() else {
            eprintln!("нет звукового устройства — тест движка пропущен");
            return;
        };
        let buffer = Arc::new(render(&recipe(2), SAMPLE_RATE));
        engine.play(Arc::clone(&buffer));
        assert!(engine.is_playing());
        engine.set_volume(0.3);
        engine.stop();
        assert!(!engine.is_playing());
    }

    #[test]
    fn peaks_have_requested_length() {
        let samples = render(&recipe(7), SAMPLE_RATE);
        let peaks = peaks(&samples, 64);
        assert_eq!(peaks.len(), 64);
        assert!(peaks.iter().any(|peak| *peak > 0.0));
    }
}
