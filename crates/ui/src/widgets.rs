//! Мелкие виджеты, которых нет в egui: иконки оболочки и квадрат вкуса.

use egui::{
    Align2, Color32, CornerRadius, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use westfolk_core::TastePoint;

use crate::i18n::{Lang, Text, tr};
use crate::theme::{self, Theme};

/// Три горизонтальные черты — вход в настройки.
pub fn menu_button(ui: &mut Ui, rect: Rect, theme: &Theme) -> Response {
    let response = ui.interact(rect, Id::unique("westfolk_menu"), Sense::click());
    let color = if response.hovered() {
        theme.text
    } else {
        theme.text_dim
    };
    let width = 16.0;
    let painter = ui.painter();
    for offset in [-5.0, 0.0, 5.0] {
        painter.line_segment(
            [
                pos2(rect.center().x - width / 2.0, rect.center().y + offset),
                pos2(rect.center().x + width / 2.0, rect.center().y + offset),
            ],
            Stroke::new(1.5, color),
        );
    }
    response
}

/// Лупа — вход в поиск.
pub fn search_button(ui: &mut Ui, rect: Rect, theme: &Theme) -> Response {
    let response = ui.interact(rect, Id::unique("westfolk_search"), Sense::click());
    let color = if response.hovered() {
        theme.text
    } else {
        theme.text_dim
    };
    let center = pos2(rect.center().x - 1.5, rect.center().y - 1.5);
    ui.painter()
        .circle_stroke(center, 6.0, Stroke::new(1.6, color));
    ui.painter().line_segment(
        [
            pos2(center.x + 4.5, center.y + 4.5),
            pos2(center.x + 9.0, center.y + 9.0),
        ],
        Stroke::new(1.6, color),
    );
    response
}

/// Шеврон влево — возврат с экрана настроек.
pub fn back_button(ui: &mut Ui, rect: Rect, theme: &Theme) -> Response {
    let response = ui.interact(rect, Id::unique("westfolk_back"), Sense::click());
    let color = if response.hovered() {
        theme.text
    } else {
        theme.text_dim
    };
    let center = rect.center();
    let stroke = Stroke::new(2.0, color);
    ui.painter().line_segment(
        [
            pos2(center.x + 4.0, center.y - 7.0),
            pos2(center.x - 4.0, center.y),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            pos2(center.x - 4.0, center.y),
            pos2(center.x + 4.0, center.y + 7.0),
        ],
        stroke,
    );
    response
}

/// Квадрат вкуса: четыре угла-темы, точка задаёт веса. Возвращает `true`,
/// если пользователь подвинул точку.
pub fn taste_square(ui: &mut Ui, theme: &Theme, lang: Lang, taste: &mut TastePoint) -> bool {
    let side = ui.available_width().clamp(160.0, 240.0);
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(rect, CornerRadius::same(theme::RADIUS_MD), theme.surface);
    painter.rect_stroke(
        rect,
        CornerRadius::same(theme::RADIUS_MD),
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );

    let labels = [
        (Align2::LEFT_TOP, tr(lang, Text::Geometry)),
        (Align2::RIGHT_TOP, tr(lang, Text::Fractals)),
        (Align2::LEFT_BOTTOM, tr(lang, Text::Noise)),
        (Align2::RIGHT_BOTTOM, tr(lang, Text::Morph)),
    ];
    let inset = 8.0;
    let anchor = |align: Align2| match align {
        Align2::LEFT_TOP => pos2(rect.min.x + inset, rect.min.y + inset),
        Align2::RIGHT_TOP => pos2(rect.max.x - inset, rect.min.y + inset),
        Align2::LEFT_BOTTOM => pos2(rect.min.x + inset, rect.max.y - inset),
        _ => pos2(rect.max.x - inset, rect.max.y - inset),
    };
    for (align, text) in labels {
        painter.text(
            anchor(align),
            align,
            text,
            theme::Theme::font(10.0),
            theme.text_dim,
        );
    }

    let inner = rect.shrink(22.0);
    let dot = pos2(
        inner.min.x + inner.width() * taste.x.clamp(0.0, 1.0),
        inner.min.y + inner.height() * taste.y.clamp(0.0, 1.0),
    );

    let response = ui.interact(inner, Id::unique("westfolk_taste"), Sense::click_and_drag());
    let mut changed = false;
    if let Some(pointer) = response.interact_pointer_pos() {
        let x = ((pointer.x - inner.min.x) / inner.width()).clamp(0.0, 1.0);
        let y = ((pointer.y - inner.min.y) / inner.height()).clamp(0.0, 1.0);
        if (x - taste.x).abs() > f32::EPSILON || (y - taste.y).abs() > f32::EPSILON {
            taste.x = x;
            taste.y = y;
            changed = true;
        }
    }

    painter.circle_stroke(dot, 9.0, Stroke::new(1.0, theme.cyan));
    painter.circle_filled(dot, 5.5, Color32::WHITE);
    changed
}
