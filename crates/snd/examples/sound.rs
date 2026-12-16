//! Звук из ключа в WAV: послушать без запуска приложения.
//!
//! `cargo run -p westfolk-snd --example sound -- export/sound.wav`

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

    westfolk_snd::write_wav(
        std::path::Path::new(&path),
        &samples,
        westfolk_snd::SAMPLE_RATE,
    )
    .expect("WAV записывается");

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
