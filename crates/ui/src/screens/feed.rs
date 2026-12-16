//! Лента: пока один кадр генератора на весь экран плюс подпись.
//!
//! Свайп, правый рейл и звук появятся в следующих фазах; сетка уже та же.

use egui::{Align2, Rect, RichText, Sense, Ui, pos2, vec2};

use crate::i18n::{Lang, Text, theme_text, tr};
use crate::screens::Preview;
use crate::theme::{self, Theme};

pub fn show(ui: &mut Ui, theme: &Theme, lang: Lang, preview: Option<Preview>) {
    let available = ui.available_rect_before_wrap();
    let Some(preview) = preview else {
        placeholder(ui, theme, lang);
        return;
    };

    // Вертикаль 9:16, вписанная в доступное место.
    let mut height = available.height();
    let mut width = height * 9.0 / 16.0;
    if available.width() >= theme::DESKTOP_BREAKPOINT && width > theme::PHONE_WIDTH {
        width = theme::PHONE_WIDTH;
        height = width * 16.0 / 9.0;
    }
    if width > available.width() {
        width = available.width();
        height = width * 16.0 / 9.0;
    }

    let rect = Rect::from_center_size(available.center(), vec2(width, height));
    let response = ui.interact(rect, egui::Id::unique("westfolk_preview"), Sense::hover());

    ui.painter().image(
        preview.texture,
        rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );

    let caption = format!(
        "{} · {} c",
        tr(lang, theme_text(preview.theme)),
        preview.duration_ms / 1000
    );
    let anchor = pos2(rect.min.x + 14.0, rect.max.y - 22.0);
    ui.painter().text(
        anchor + vec2(1.0, 1.0),
        Align2::LEFT_CENTER,
        &caption,
        theme::Theme::font(theme::FONT_SMALL),
        egui::Color32::BLACK,
    );
    ui.painter().text(
        anchor,
        Align2::LEFT_CENTER,
        &caption,
        theme::Theme::font(theme::FONT_SMALL),
        theme.text,
    );

    if response.hovered() {
        ui.ctx().request_repaint();
    }
}

fn placeholder(ui: &mut Ui, theme: &Theme, lang: Lang) {
    ui.add_space(64.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(tr(lang, Text::FeedPlaceholder))
                .size(theme::FONT_TITLE)
                .color(theme.text),
        );
        ui.add_space(10.0);
        ui.label(
            RichText::new(tr(lang, Text::FeedHint))
                .size(theme::FONT_BODY)
                .color(theme.text_dim),
        );
    });
}
