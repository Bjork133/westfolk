//! Параметры контента, выведенные из ключа видео.
//!
//! Один и тот же ключ всегда даёт один и тот же кадр: здесь нет ни часов, ни
//! случайности — только чистая функция от ключа.

use serde::{Deserialize, Serialize};

use crate::Key;
use crate::settings::Theme;

/// Что именно показывает карточка.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentType {
    Photo,
    Video,
    Collage,
}

impl ContentType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Photo => "photo",
            Self::Video => "video",
            Self::Collage => "collage",
        }
    }
}

/// Палитра в Oklch: база, разброс по тону, насыщенность, светлота.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Palette {
    pub base_hue: f32,
    pub spread: f32,
    pub saturation: f32,
    pub lightness: f32,
}

impl Palette {
    /// Три опорных цвета (тень, середина, свет) в линейном sRGB — ровно то,
    /// что принимает шейдер.
    pub fn colors(self) -> [[f32; 3]; 3] {
        let chroma = 0.02 + self.saturation.clamp(0.0, 1.0) * 0.20;
        let hue = self.base_hue.clamp(0.0, 1.0) * std::f32::consts::TAU;
        let spread = self.spread.clamp(0.0, 1.0) * std::f32::consts::TAU;
        let light = self.lightness.clamp(0.0, 1.0);

        [
            oklch_to_linear(0.16 + light * 0.10, chroma * 0.55, hue),
            oklch_to_linear(0.45 + light * 0.20, chroma, hue + spread * 0.45),
            oklch_to_linear(0.78 + light * 0.14, chroma * 0.75, hue + spread),
        ]
    }
}

/// Параметры генератора шума.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoiseParams {
    pub scale: f32,
    pub warp: f32,
    pub speed: f32,
    pub octaves: u32,
    pub contrast: f32,
    pub seed: u32,
}

/// Параметры геометрии: симметрия, кольца, вращение, толщина линий, свечение.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeometryParams {
    pub symmetry: u32,
    pub rings: f32,
    pub spin: f32,
    pub weight: f32,
    pub glow: f32,
}

/// Параметры фрактала: окно, зум, вид, фаза, число итераций.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FractalParams {
    pub center_x: f32,
    pub center_y: f32,
    pub zoom: f32,
    pub kind: u32,
    pub phase: f32,
    pub iterations: u32,
}

/// Параметры полиморфизма: число фигур, скорость, искажение, свечение контура.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MorphParams {
    pub shapes: u32,
    pub speed: f32,
    pub warp: f32,
    pub glow: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoParams {
    pub content_type: ContentType,
    pub theme: Theme,
    pub duration_ms: u32,
    pub palette: Palette,
    pub noise: NoiseParams,
    pub geometry: GeometryParams,
    pub fractals: FractalParams,
    pub morph: MorphParams,
}

pub const MIN_DURATION_MS: u32 = 15_000;
pub const MAX_DURATION_MS: u32 = 180_000;

impl VideoParams {
    /// Всё содержимое видео из ключа.
    pub fn from_key(key: &Key) -> Self {
        let mut rng = Rng::from_key(key);

        let theme = Theme::ALL[(rng.next_u64() % Theme::ALL.len() as u64) as usize];
        let content_type = match rng.f32() {
            r if r < 0.70 => ContentType::Video,
            r if r < 0.85 => ContentType::Photo,
            _ => ContentType::Collage,
        };

        // Короткие видео встречаются чаще длинных.
        let stretched = rng.f32() * rng.f32();
        let duration_ms = MIN_DURATION_MS
            + ((MAX_DURATION_MS - MIN_DURATION_MS) as f32 * stretched).round() as u32;

        let palette = Palette {
            base_hue: rng.f32(),
            spread: rng.range(0.02, 0.35),
            saturation: rng.range(0.25, 0.95),
            lightness: rng.range(0.15, 0.85),
        };

        let noise = NoiseParams {
            scale: rng.range(0.6, 6.0),
            warp: rng.range(0.0, 1.2),
            speed: rng.range(0.04, 0.35),
            octaves: rng.u32_in(2, 6),
            contrast: rng.range(0.7, 1.6),
            seed: rng.next_u64() as u32,
        };

        // Новые темы разыгрываются после шума, чтобы параметры шума для уже
        // существующих ключей не менялись при добавлении генераторов.
        let geometry = GeometryParams {
            symmetry: rng.u32_in(3, 12),
            rings: rng.range(2.0, 9.0),
            spin: rng.range(0.05, 0.8),
            weight: rng.range(0.05, 1.0),
            glow: rng.range(0.2, 1.0),
        };

        let fractals = FractalParams {
            center_x: rng.range(-0.6, 0.6),
            center_y: rng.range(-0.6, 0.6),
            zoom: rng.range(0.6, 2.4),
            kind: rng.u32_in(0, 2),
            phase: rng.range(0.0, std::f32::consts::TAU),
            iterations: rng.u32_in(48, 160),
        };

        let morph = MorphParams {
            shapes: rng.u32_in(2, 8),
            speed: rng.range(0.1, 0.8),
            warp: rng.range(0.0, 1.0),
            glow: rng.range(0.2, 1.0),
        };

        Self {
            content_type,
            theme,
            duration_ms,
            palette,
            noise,
            geometry,
            fractals,
            morph,
        }
    }
}

/// Oklch → линейный sRGB. Хрома можно вынести за пределы гаммы, результат
/// прижимается к [0, 1], чтобы шейдер не получал отрицательных цветов.
fn oklch_to_linear(l: f32, c: f32, h_rad: f32) -> [f32; 3] {
    let a = c * h_rad.cos();
    let b = c * h_rad.sin();

    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let r = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3;
    let g = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_38 * s3;
    let bl = -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3;

    [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), bl.clamp(0.0, 1.0)]
}

/// Маленький детерминированный генератор (SplitMix64). Нужен только для
/// раскладки параметров из ключа, поэтому без внешних зависимостей.
pub struct Rng(u64);

impl Rng {
    pub fn from_key(key: &Key) -> Self {
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&key.as_bytes()[..8]);
        Self::from_bytes(bytes)
    }

    pub fn from_bytes(bytes: [u8; 8]) -> Self {
        Self(u64::from_le_bytes(bytes))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Равномерное значение в [0, 1).
    pub fn f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / (1u64 << 24) as f32
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.f32()
    }

    /// Целое в диапазоне [low, high] включительно.
    pub fn u32_in(&mut self, low: u32, high: u32) -> u32 {
        low + (self.next_u64() % (high - low + 1) as u64) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WorldSeed;

    fn key(phrase: &str, ticket: u64) -> Key {
        let seed = WorldSeed::from_phrase(phrase);
        let author = crate::author_key(&seed, ticket);
        crate::video_key(&author, 0, 0)
    }

    #[test]
    fn params_are_deterministic() {
        let key = key("вавилон", 0);
        assert_eq!(VideoParams::from_key(&key), VideoParams::from_key(&key));
    }

    #[test]
    fn different_keys_differ() {
        let first = VideoParams::from_key(&key("вавилон", 0));
        let second = VideoParams::from_key(&key("вавилон", 1));
        assert_ne!(first, second);
    }

    #[test]
    fn params_stay_in_agreed_ranges() {
        for ticket in 0..64 {
            let params = VideoParams::from_key(&key("диапазоны", ticket));
            assert!((MIN_DURATION_MS..=MAX_DURATION_MS).contains(&params.duration_ms));
            assert!((0.0..=1.0).contains(&params.palette.base_hue));
            assert!((0.0..=1.0).contains(&params.palette.spread));
            assert!((0.0..=1.0).contains(&params.palette.saturation));
            assert!((0.0..=1.0).contains(&params.palette.lightness));
            assert!((0.6..=6.0).contains(&params.noise.scale));
            assert!((0.0..=1.2).contains(&params.noise.warp));
            assert!((0.04..=0.35).contains(&params.noise.speed));
            assert!((2..=6).contains(&params.noise.octaves));
            assert!((0.7..=1.6).contains(&params.noise.contrast));
            assert!((3..=12).contains(&params.geometry.symmetry));
            assert!((2.0..=9.0).contains(&params.geometry.rings));
            assert!((0.05..=0.8).contains(&params.geometry.spin));
            assert!((0.05..=1.0).contains(&params.geometry.weight));
            assert!((0.2..=1.0).contains(&params.geometry.glow));
            assert!((-0.6..=0.6).contains(&params.fractals.center_x));
            assert!((-0.6..=0.6).contains(&params.fractals.center_y));
            assert!((0.6..=2.4).contains(&params.fractals.zoom));
            assert!((0..=2).contains(&params.fractals.kind));
            assert!((48..=160).contains(&params.fractals.iterations));
            assert!((2..=8).contains(&params.morph.shapes));
            assert!((0.1..=0.8).contains(&params.morph.speed));
            assert!((0.0..=1.0).contains(&params.morph.warp));
            assert!((0.2..=1.0).contains(&params.morph.glow));
        }
    }

    #[test]
    fn palette_colors_are_in_gamut() {
        for ticket in 0..32 {
            let params = VideoParams::from_key(&key("палитра", ticket));
            for color in params.palette.colors() {
                for channel in color {
                    assert!(
                        (0.0..=1.0).contains(&channel),
                        "канал {channel} вне гаммы при ticket={ticket}"
                    );
                }
            }
        }
    }

    #[test]
    fn rng_is_stable_and_bounded() {
        let mut left = Rng::from_key(&key("rng", 7));
        let mut right = Rng::from_key(&key("rng", 7));
        for _ in 0..1000 {
            let value = left.f32();
            assert_eq!(value, right.f32());
            assert!((0.0..1.0).contains(&value));
        }
    }
}
