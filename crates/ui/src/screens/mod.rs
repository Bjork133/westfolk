//! Экраны приложения: лента и настройки.

pub mod collection;
pub mod editor;
pub mod feed;
pub mod inbox;
pub mod profile;
pub mod search;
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
    pub liked: bool,
    pub saved: bool,
    pub following: bool,
    /// Прогресс внутри видео, 0..1.
    pub progress: f32,
    /// Имя звука и угол поворота диска.
    pub sound_name: String,
    pub disc_angle: f32,
    /// Цвет аватарки, пока авторы не генерируют настоящие.
    pub avatar: [u8; 3],
}

/// Что пользователь сделал на рейле.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FeedAction {
    Like,
    Save,
    Follow,
    Comment,
    Share,
    OpenAuthor,
    OpenSound,
}

/// Один комментарий для шторки.
#[derive(Clone, Debug)]
pub struct CommentView {
    pub author: String,
    pub body: String,
    pub is_user: bool,
}

/// Состояние шторки комментариев.
#[derive(Clone, Debug, Default)]
pub struct CommentsSheet {
    pub count: i64,
    pub rows: Vec<CommentView>,
    pub draft: String,
}

/// Состояние шторки «Поделиться».
#[derive(Clone, Debug, Default)]
pub struct ShareSheet {
    pub status: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ShareOutcome {
    #[default]
    None,
    Close,
    Download,
    CopyLink,
}

/// Что шторка просит у приложения.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CommentsOutcome {
    #[default]
    None,
    Close,
    Send,
}

/// Итог кадра ленты: действие на рейле и просьба шторки.
#[derive(Clone, Copy, Debug, Default)]
pub struct FeedResponse {
    pub action: Option<FeedAction>,
    pub comments: CommentsOutcome,
    pub share: ShareOutcome,
}
