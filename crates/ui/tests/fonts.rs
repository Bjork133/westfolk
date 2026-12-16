//! Проверка шрифта: в интерфейсе два языка, русский обязан рисоваться.

use egui::{Context, FontId};
use westfolk_ui::theme;

#[test]
fn proportional_font_has_cyrillic() {
    let ctx = Context::default();
    theme::DARK.apply(&ctx);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.label("проверка шрифта");
    });
    output.textures_delta.clear();

    let has = ctx.fonts_mut(|fonts| {
        fonts.has_glyphs(
            &FontId::proportional(16.0),
            "Для тебя Подписки Главная Друзья Входящие Профиль",
        )
    });
    assert!(has, "встроенный Inter не содержит кириллицу");
}
