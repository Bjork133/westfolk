//! Настройки мира: то, что пользователь меняет в интерфейсе и что влияет на
//! генерацию и ленту.
//!
//! Все значения проходят [`Settings::sanitized`] — в базе и в UI не должно
//! оказаться периода в ноль секунд или координаты вкуса за пределами квадрата.

use serde::{Deserialize, Serialize};

/// Четыре угла квадрата вкуса и одновременно четыре семейства генераторов.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Geometry,
    Fractals,
    Noise,
    Morph,
}

impl Theme {
    pub const ALL: [Self; 4] = [Self::Geometry, Self::Fractals, Self::Noise, Self::Morph];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Geometry => "geometry",
            Self::Fractals => "fractals",
            Self::Noise => "noise",
            Self::Morph => "morph",
        }
    }

    pub fn from_name(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.as_str() == value)
    }
}

/// Точка в квадрате вкуса. Углы: (0,0) геометрия, (1,0) фракталы,
/// (0,1) шум, (1,1) полиморфизм.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TastePoint {
    pub x: f32,
    pub y: f32,
}

impl Default for TastePoint {
    fn default() -> Self {
        Self { x: 0.5, y: 0.5 }
    }
}

impl TastePoint {
    /// Веса четырёх тем через билинейную интерполяцию углов.
    pub fn weights(self) -> [(Theme, f32); 4] {
        let x = self.x.clamp(0.0, 1.0);
        let y = self.y.clamp(0.0, 1.0);
        [
            (Theme::Geometry, (1.0 - x) * (1.0 - y)),
            (Theme::Fractals, x * (1.0 - y)),
            (Theme::Noise, (1.0 - x) * y),
            (Theme::Morph, x * y),
        ]
    }

    fn sanitized(self) -> Self {
        Self {
            x: self.x.clamp(0.0, 1.0),
            y: self.y.clamp(0.0, 1.0),
        }
    }
}

/// Смесь алфавитов вавилонского текста. Нормируется в сумму 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alphabets {
    pub ru: f32,
    pub en: f32,
}

impl Default for Alphabets {
    fn default() -> Self {
        Self { ru: 0.5, en: 0.5 }
    }
}

impl Alphabets {
    pub fn normalized(self) -> Self {
        let ru = self.ru.max(0.0);
        let en = self.en.max(0.0);
        let sum = ru + en;
        if sum <= f32::EPSILON {
            Self::default()
        } else {
            Self {
                ru: ru / sum,
                en: en / sum,
            }
        }
    }

    /// Вероятность того, что очередной символ — кириллица.
    pub fn ru_chance(self) -> f32 {
        self.normalized().ru
    }
}

/// Язык интерфейса: авто по системе либо принудительно.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LangPref {
    #[default]
    Auto,
    Ru,
    En,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// Сколько последних просмотренных авторов считаются активными.
    pub n_active: u32,
    /// Как часто автору выдаётся новый видеоключ.
    pub key_period_secs: u64,
    pub taste: TastePoint,
    pub alphabets: Alphabets,
    pub lang: LangPref,
    /// Гладкость картинки: чем выше, тем меньше разброс цвета между соседними
    /// пикселями. Применяется при рендере, а не при выводе ключей.
    pub smoothness: f32,
    /// Громкость звука, 0..1.
    pub volume: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            n_active: 10,
            key_period_secs: 6 * 60 * 60,
            taste: TastePoint::default(),
            alphabets: Alphabets::default(),
            lang: LangPref::Auto,
            smoothness: 0.5,
            volume: 0.7,
        }
    }
}

pub const MIN_KEY_PERIOD_SECS: u64 = 60;
pub const MAX_KEY_PERIOD_SECS: u64 = 30 * 24 * 60 * 60;
pub const MAX_N_ACTIVE: u32 = 100;

impl Settings {
    /// Приводит значения в допустимые границы. Идемпотентно.
    pub fn sanitized(mut self) -> Self {
        self.n_active = self.n_active.clamp(1, MAX_N_ACTIVE);
        self.key_period_secs = self
            .key_period_secs
            .clamp(MIN_KEY_PERIOD_SECS, MAX_KEY_PERIOD_SECS);
        self.taste = self.taste.sanitized();
        self.alphabets = self.alphabets.normalized();
        self.smoothness = self.smoothness.clamp(0.0, 1.0);
        self.volume = self.volume.clamp(0.0, 1.0);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_agreed_world() {
        let settings = Settings::default();
        assert_eq!(settings.n_active, 10);
        assert_eq!(settings.key_period_secs, 6 * 60 * 60);
        assert_eq!(settings.taste, TastePoint::default());
        assert_eq!(settings.alphabets, Alphabets::default());
        assert_eq!(settings.lang, LangPref::Auto);
        assert!((settings.smoothness - 0.5).abs() < 1e-6);
        assert!((settings.volume - 0.7).abs() < 1e-6);
    }

    #[test]
    fn sanitize_clamps_every_field() {
        let broken = Settings {
            n_active: 0,
            key_period_secs: 0,
            taste: TastePoint { x: 4.0, y: -2.0 },
            alphabets: Alphabets { ru: -1.0, en: 0.0 },
            lang: LangPref::Ru,
            smoothness: 2.5,
            volume: -1.0,
        }
        .sanitized();
        assert_eq!(broken.n_active, 1);
        assert_eq!(broken.key_period_secs, MIN_KEY_PERIOD_SECS);
        assert_eq!(broken.taste, TastePoint { x: 1.0, y: 0.0 });
        assert_eq!(broken.alphabets, Alphabets::default());
        assert!((broken.smoothness - 1.0).abs() < 1e-6);
        assert!((broken.volume - 0.0).abs() < 1e-6);
    }

    #[test]
    fn taste_corner_selects_single_theme() {
        let fractals = TastePoint { x: 1.0, y: 0.0 }.weights();
        let top = fractals
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .expect("веса непустые");
        assert_eq!(top.0, Theme::Fractals);
        assert!((top.1 - 1.0).abs() < 1e-6);
    }

    #[test]
    fn taste_weights_sum_to_one() {
        for x in [0.0, 0.25, 0.5, 1.0] {
            for y in [0.0, 0.3, 0.75, 1.0] {
                let sum: f32 = TastePoint { x, y }.weights().iter().map(|w| w.1).sum();
                assert!(
                    (sum - 1.0).abs() < 1e-5,
                    "сумма весов {sum} при x={x}, y={y}"
                );
            }
        }
    }

    #[test]
    fn alphabets_normalize() {
        let mixed = Alphabets { ru: 3.0, en: 1.0 }.normalized();
        assert!((mixed.ru - 0.75).abs() < 1e-6);
        assert!((mixed.en - 0.25).abs() < 1e-6);
        assert!((mixed.ru_chance() - 0.75).abs() < 1e-6);
    }
}
