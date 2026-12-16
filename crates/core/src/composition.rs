//! Композиция видео: один или несколько слоёв генераторов с прозрачностью.
//!
//! Старые записи в базе хранят один `VideoParams`; парсер понимает и их, и
//! новую композицию, поэтому миграция данных не нужна.

use serde::{Deserialize, Serialize};

use crate::Key;
use crate::content::VideoParams;
use crate::settings::Theme;

/// Сколько слоёв максимум поддерживает рендер.
pub const MAX_LAYERS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub params: VideoParams,
    pub opacity: f32,
}

impl Layer {
    pub fn new(params: VideoParams, opacity: f32) -> Self {
        Self {
            params,
            opacity: opacity.clamp(0.0, 1.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Composition {
    pub layers: Vec<Layer>,
}

impl Composition {
    pub fn single(params: VideoParams) -> Self {
        Self {
            layers: vec![Layer::new(params, 1.0)],
        }
    }

    pub fn from_key(key: &Key) -> Self {
        Self::single(VideoParams::from_key(key))
    }

    /// Разбирает и новую композицию, и старый одиночный `VideoParams`.
    pub fn parse(json: &str) -> Option<Self> {
        if let Ok(composition) = serde_json::from_str::<Composition>(json) {
            if !composition.layers.is_empty() {
                return Some(composition);
            }
        }
        serde_json::from_str::<VideoParams>(json)
            .ok()
            .map(Self::single)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn base(&self) -> &VideoParams {
        &self.layers[0].params
    }

    pub fn theme(&self) -> Theme {
        self.base().theme
    }

    pub fn duration_ms(&self) -> u32 {
        self.base().duration_ms
    }

    /// Не больше [`MAX_LAYERS`], каждая прозрачность в допустимых пределах.
    pub fn sanitized(mut self) -> Self {
        self.layers.truncate(MAX_LAYERS);
        if self.layers.is_empty() {
            return Self {
                layers: vec![Layer::new(
                    VideoParams::from_key(&Key::from_bytes([0; 32])),
                    1.0,
                )],
            };
        }
        for layer in &mut self.layers {
            layer.opacity = layer.opacity.clamp(0.0, 1.0);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WorldSeed;

    fn params(ticket: u64) -> VideoParams {
        let seed = WorldSeed::from_phrase("слои");
        let author = crate::author_key(&seed, ticket);
        VideoParams::from_key(&crate::video_key(&author, 0, 0))
    }

    #[test]
    fn composition_roundtrip() {
        let composition = Composition {
            layers: vec![Layer::new(params(0), 1.0), Layer::new(params(1), 0.4)],
        };
        let json = composition.to_json().expect("json");
        let parsed = Composition::parse(&json).expect("парсится");
        assert_eq!(parsed.layers.len(), 2);
        assert!((parsed.layers[1].opacity - 0.4).abs() < 1e-6);
    }

    #[test]
    fn old_single_params_still_parse() {
        let single = params(2);
        let json = serde_json::to_string(&single).expect("json");
        let parsed = Composition::parse(&json).expect("парсится как один слой");
        assert_eq!(parsed.layers.len(), 1);
        assert_eq!(parsed.base().theme, single.theme);
    }

    #[test]
    fn sanitize_caps_layers_and_opacity() {
        let composition = Composition {
            layers: vec![
                Layer::new(params(0), 2.0),
                Layer::new(params(1), -1.0),
                Layer::new(params(2), 0.5),
                Layer::new(params(3), 0.5),
            ],
        }
        .sanitized();
        assert_eq!(composition.layers.len(), MAX_LAYERS);
        assert!((composition.layers[0].opacity - 1.0).abs() < 1e-6);
        assert!((composition.layers[1].opacity - 0.0).abs() < 1e-6);
    }
}
