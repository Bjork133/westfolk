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
    /// Когда слой появляется и исчезает внутри видео.
    #[serde(default)]
    pub start_ms: u32,
    #[serde(default)]
    pub end_ms: Option<u32>,
    /// Длительность плавного появления и исчезновения.
    #[serde(default)]
    pub fade_ms: u32,
    /// Второй ключ: к нему параметры плавно переходят за окно видимости.
    #[serde(default)]
    pub end_params: Option<VideoParams>,
}

impl Layer {
    pub fn new(params: VideoParams, opacity: f32) -> Self {
        Self {
            params,
            opacity: opacity.clamp(0.0, 1.0),
            start_ms: 0,
            end_ms: None,
            fade_ms: 0,
            end_params: None,
        }
    }

    pub fn end_at(&self, duration_ms: u32) -> u32 {
        self.end_ms.unwrap_or(duration_ms).min(duration_ms)
    }

    /// Параметры слоя в момент `time_ms`: линейный переход к `end_params`.
    pub fn params_at(&self, time_ms: u32, duration_ms: u32) -> VideoParams {
        let Some(end) = self.end_params else {
            return self.params;
        };
        let window_end = self.end_at(duration_ms).max(self.start_ms + 1);
        let span = (window_end - self.start_ms).max(1) as f32;
        let progress = ((time_ms.saturating_sub(self.start_ms)) as f32 / span).clamp(0.0, 1.0);
        blend_params(self.params, end, progress)
    }

    /// Прозрачность слоя в момент `time_ms`: окно видимости и плавные края.
    pub fn opacity_at(&self, time_ms: u32, duration_ms: u32) -> f32 {
        let end = self.end_at(duration_ms);
        if time_ms < self.start_ms || time_ms > end {
            return 0.0;
        }
        let mut value = self.opacity.clamp(0.0, 1.0);
        let fade = self.fade_ms as f32;
        if fade > 0.0 {
            let into = (time_ms.saturating_sub(self.start_ms)) as f32 / fade;
            let out = (end.saturating_sub(time_ms)) as f32 / fade;
            value *= into.min(out).clamp(0.0, 1.0);
        }
        value.clamp(0.0, 1.0)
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
            if let Some(end) = layer.end_ms {
                if end <= layer.start_ms {
                    layer.end_ms = Some(layer.start_ms + 1);
                }
            }
        }
        self
    }
}

fn lerp(start: f32, end: f32, t: f32) -> f32 {
    start + (end - start) * t
}

fn lerp_u32(start: u32, end: u32, t: f32) -> u32 {
    (lerp(start as f32, end as f32, t)).round() as u32
}

/// Линейный переход между двумя наборами параметров одного слоя.
pub fn blend_params(start: VideoParams, end: VideoParams, t: f32) -> VideoParams {
    let t = t.clamp(0.0, 1.0);
    let mut out = start;
    out.duration_ms = lerp_u32(start.duration_ms, end.duration_ms, t).max(1);
    out.palette.base_hue = lerp(start.palette.base_hue, end.palette.base_hue, t);
    out.palette.spread = lerp(start.palette.spread, end.palette.spread, t);
    out.palette.saturation = lerp(start.palette.saturation, end.palette.saturation, t);
    out.palette.lightness = lerp(start.palette.lightness, end.palette.lightness, t);

    out.noise.scale = lerp(start.noise.scale, end.noise.scale, t);
    out.noise.warp = lerp(start.noise.warp, end.noise.warp, t);
    out.noise.speed = lerp(start.noise.speed, end.noise.speed, t);
    out.noise.contrast = lerp(start.noise.contrast, end.noise.contrast, t);
    out.noise.octaves = lerp_u32(start.noise.octaves, end.noise.octaves, t);

    out.geometry.symmetry = lerp_u32(start.geometry.symmetry, end.geometry.symmetry, t);
    out.geometry.rings = lerp(start.geometry.rings, end.geometry.rings, t);
    out.geometry.spin = lerp(start.geometry.spin, end.geometry.spin, t);
    out.geometry.weight = lerp(start.geometry.weight, end.geometry.weight, t);
    out.geometry.glow = lerp(start.geometry.glow, end.geometry.glow, t);

    out.fractals.center_x = lerp(start.fractals.center_x, end.fractals.center_x, t);
    out.fractals.center_y = lerp(start.fractals.center_y, end.fractals.center_y, t);
    out.fractals.zoom = lerp(start.fractals.zoom, end.fractals.zoom, t);
    out.fractals.kind = lerp_u32(start.fractals.kind, end.fractals.kind, t);
    out.fractals.phase = lerp(start.fractals.phase, end.fractals.phase, t);
    out.fractals.iterations = lerp_u32(start.fractals.iterations, end.fractals.iterations, t);

    out.morph.shapes = lerp_u32(start.morph.shapes, end.morph.shapes, t);
    out.morph.speed = lerp(start.morph.speed, end.morph.speed, t);
    out.morph.warp = lerp(start.morph.warp, end.morph.warp, t);
    out.morph.glow = lerp(start.morph.glow, end.morph.glow, t);
    out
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
    fn layer_window_and_fades() {
        let mut layer = Layer::new(params(0), 1.0);
        layer.start_ms = 1_000;
        layer.end_ms = Some(5_000);
        layer.fade_ms = 500;

        assert_eq!(layer.opacity_at(500, 10_000), 0.0);
        assert!((layer.opacity_at(1_250, 10_000) - 0.5).abs() < 1e-5);
        assert!((layer.opacity_at(3_000, 10_000) - 1.0).abs() < 1e-5);
        assert!((layer.opacity_at(4_750, 10_000) - 0.5).abs() < 1e-5);
        assert_eq!(layer.opacity_at(5_100, 10_000), 0.0);
    }

    #[test]
    fn params_blend_between_keys() {
        let start = params(0);
        let mut end = start;
        end.palette.base_hue = 0.9;
        end.noise.scale = 5.0;

        let mut layer = Layer::new(start, 1.0);
        layer.end_params = Some(end);
        layer.end_ms = Some(10_000);

        let at_start = layer.params_at(0, 10_000);
        assert!((at_start.palette.base_hue - start.palette.base_hue).abs() < 1e-6);

        let middle = layer.params_at(5_000, 10_000);
        let expected = (start.palette.base_hue + 0.9) / 2.0;
        assert!((middle.palette.base_hue - expected).abs() < 1e-3);

        let at_end = layer.params_at(10_000, 10_000);
        assert!((at_end.palette.base_hue - 0.9).abs() < 1e-6);
        assert!((at_end.noise.scale - 5.0).abs() < 1e-6);
    }

    #[test]
    fn old_compositions_without_timeline_still_parse() {
        let json = r#"{"layers":[{"params":{"content_type":"video","theme":"noise","duration_ms":15000,"palette":{"base_hue":0.5,"spread":0.1,"saturation":0.5,"lightness":0.5},"noise":{"scale":2.0,"warp":0.2,"speed":0.1,"octaves":3,"contrast":1.0,"seed":7},"geometry":{"symmetry":6,"rings":4.0,"spin":0.3,"weight":0.5,"glow":0.5},"fractals":{"center_x":0.0,"center_y":0.0,"zoom":1.0,"kind":0,"phase":0.0,"iterations":64},"morph":{"shapes":4,"speed":0.3,"warp":0.2,"glow":0.5}},"opacity":1.0}]}"#;
        let parsed = Composition::parse(json).expect("старая композиция парсится");
        assert_eq!(parsed.layers[0].start_ms, 0);
        assert_eq!(parsed.layers[0].end_ms, None);
        assert_eq!(parsed.layers[0].fade_ms, 0);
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
