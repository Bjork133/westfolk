//! Интерфейс westfolk: токены темы, строки ru/en, оболочка и экраны.
//!
//! Вид намеренно повторяет приложение TikTok: чёрный фон, белый текст, красный
//! и циановый акценты, правый рейл, нижняя панель. Проприетарные шрифты и
//! иконки TikTok не используются — только свободные аналоги.

pub mod i18n;
pub mod icons;
pub mod screens;
pub mod shell;
pub mod theme;
pub mod widgets;

pub use i18n::{Lang, Text, resolve, tr};
pub use icons::{IconKind, Icons};
pub use theme::Theme;
