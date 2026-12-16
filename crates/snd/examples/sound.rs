//! Звук из ключа в WAV: послушать без запуска приложения.
//!
//! `cargo run -p westfolk-snd --example sound -- export/sound.wav`

use std::io::Write;

use westfolk_core::{SoundRecipe, WorldSeed, author_key, sound_key};

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "westfolk-sound.wav".to_owned());
    let seed = match std::env::args().nth(2) {
        Some(hex) => WorldSeed::from_hex(&hex).expect("ключ должен быть 64 hex-символа"),
        None => WorldSeed::from_phrase("westfolk"),
    };

    let author = author_key(&seed, 0);
    let recipe = SoundRecipe::from_key(&sound_key(&author, 0, 0));
    let samples = westfolk_snd::render(&recipe, westfolk_snd::SAMPLE_RATE);

    write_wav(&path, &samples, westfolk_snd::SAMPLE_RATE).expect("WAV записывается");

    let peak = samples
        .iter()
        .fold(0.0f32, |acc, sample| acc.max(sample.abs()));
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt();
    println!(
        "{path}: {:.1} c, пик {peak:.3}, RMS {rms:.3}, темп {:.0}, лад {}",
        samples.len() as f32 / 2.0 / westfolk_snd::SAMPLE_RATE as f32,
        recipe.tempo_bpm,
        recipe.scale
    );
}

fn write_wav(path: &str, samples: &[f32], sample_rate: u32) -> std::io::Result<()> {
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
