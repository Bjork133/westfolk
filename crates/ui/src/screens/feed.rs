//! Заглушка ленты до фазы 3: та же колонка и сетка, что будет у настоящей ленты.

use egui::{Align, Layout, Rect, Ui, UiBuilder, vec2};

use crate::i18n::{Lang, Text, tr};
use crate::theme::{self, Theme};

pub fn show(ui: &mut Ui, theme: &Theme, lang: Lang) {
    let available = ui.available_rect_before_wrap();
    let desktop = available.width() >= theme::DESKTOP_BREAKPOINT;
    let width = if desktop {
        theme::PHONE_WIDTH
    } else {
        available.width()
    };
    let column = Rect::from_center_size(available.center(), vec2(width, available.height()));
    let mut column_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(column)
            .layout(Layout::top_down(Align::Center)),
    );

    column_ui.add_space(64.0);
    column_ui.label(
        egui::RichText::new(tr(lang, Text::FeedPlaceholder))
            .size(theme::FONT_TITLE)
            .color(theme.text),
    );
    column_ui.add_space(10.0);

    if desktop {
        column_ui.label(
            egui::RichText::new(tr(lang, Text::DesktopHint))
                .size(theme::FONT_SMALL)
                .color(theme.cyan),
        );
        column_ui.add_space(10.0);
    }

    column_ui.set_max_width((width - 48.0).max(200.0));
    column_ui.label(
        egui::RichText::new(tr(lang, Text::FeedHint))
            .size(theme::FONT_BODY)
            .color(theme.text_dim),
    );
}
