//! Экраны приложения. Пока два: лента (с превью генератора) и настройки.

pub mod feed;
pub mod settings;

/// Кадр генератора для показа в ленте.
#[derive(Clone, Copy, Debug)]
pub struct Preview {
    pub texture: egui::TextureId,
    pub theme: westfolk_core::Theme,
    pub duration_ms: u32,
}
