//! Экраны приложения: лента и настройки.

pub mod feed;
pub mod settings;

/// Кадр ленты: текстура генератора и всё, что рисуется поверх.
#[derive(Clone, Debug)]
pub struct FeedFrame {
    pub texture: egui::TextureId,
    pub theme: westfolk_core::Theme,
    pub duration_ms: u32,
    pub author: String,
    pub caption: String,
    pub likes: i64,
    pub comments: i64,
    /// Прогресс внутри видео, 0..1.
    pub progress: f32,
    /// Цвет аватарки, пока авторы не генерируют настоящие.
    pub avatar: [u8; 3],
}
