//! Рецепт звука: всё, что нужно синтезатору, выводится из ключа звука.
//!
//! Рецепт не хранит нот и сэмплов — только параметры, из которых синтез даёт
//! один и тот же PCM на любой машине.

use serde::{Deserialize, Serialize};

use crate::Key;
use crate::content::Rng;

/// Ладовые схемы в полутонах от тоники.
pub const SCALES: [[i8; 5]; 4] = [
    [0, 3, 5, 7, 10], // минор
    [0, 2, 3, 5, 7],  // дорийский
    [0, 1, 3, 5, 8],  // фригийский
    [0, 2, 5, 7, 9],  // пентатоника
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoundRecipe {
    /// Тоника, Гц.
    pub root_hz: f32,
    /// Индекс лада в [`SCALES`].
    pub scale: u8,
    pub tempo_bpm: f32,
    /// 0 — синус, 1 — пила, 2 — квадрат, 3 — треугольник.
    pub waveform: u8,
    /// Яркость фильтра, 0..1.
    pub brightness: f32,
    /// Доля шумового слоя, 0..1.
    pub noise: f32,
    /// Громкость подложки, 0..1.
    pub pad: f32,
    /// Индекс арпеджио-рисунка.
    pub arp: u8,
}

impl SoundRecipe {
    pub fn from_key(key: &Key) -> Self {
        let mut rng = Rng::from_key(key);
        Self {
            root_hz: rng.range(55.0, 180.0),
            scale: rng.u32_in(0, (SCALES.len() - 1) as u32) as u8,
            tempo_bpm: rng.range(64.0, 148.0),
            waveform: rng.u32_in(0, 3) as u8,
            brightness: rng.range(0.25, 0.9),
            noise: rng.range(0.0, 0.55),
            pad: rng.range(0.15, 0.6),
            arp: rng.u32_in(0, 3) as u8,
        }
    }

    /// Длина петли в секундах: ровно восемь долей, чтобы шов не слышался.
    pub fn loop_secs(self) -> f32 {
        (60.0 / self.tempo_bpm) * 8.0
    }

    pub fn semitones(self, degree: usize) -> i8 {
        let scale = SCALES[(self.scale as usize).min(SCALES.len() - 1)];
        scale[degree % scale.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WorldSeed;

    fn key(ticket: u64) -> Key {
        crate::sound_key(
            &crate::author_key(&WorldSeed::from_phrase("звук"), ticket),
            0,
            0,
        )
    }

    #[test]
    fn recipe_is_deterministic() {
        assert_eq!(
            SoundRecipe::from_key(&key(1)),
            SoundRecipe::from_key(&key(1))
        );
        assert_ne!(
            SoundRecipe::from_key(&key(1)),
            SoundRecipe::from_key(&key(2))
        );
    }

    #[test]
    fn recipe_stays_in_range() {
        for ticket in 0..64 {
            let recipe = SoundRecipe::from_key(&key(ticket));
            assert!((55.0..=180.0).contains(&recipe.root_hz));
            assert!((64.0..=148.0).contains(&recipe.tempo_bpm));
            assert!(recipe.waveform < 4);
            assert!(recipe.arp < 4);
            assert!((0.0..=1.0).contains(&recipe.brightness));
            assert!((0.0..=1.0).contains(&recipe.noise));
            assert!((0.0..=1.0).contains(&recipe.pad));
            assert!((2.0..=8.0).contains(&recipe.loop_secs()));
        }
    }
}
