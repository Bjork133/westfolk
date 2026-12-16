//! Входящие: лайки, комменты и подписки на видео пользователя.

use egui::{Color32, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

use crate::i18n::{Lang, Text, tr};
use crate::icons::{IconKind, Icons};
use crate::theme::{self, Theme as UiTheme};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InboxKind {
    Like,
    Comment,
    Follow,
}

#[derive(Clone, Debug)]
pub struct InboxItem {
    pub kind: InboxKind,
    pub author: String,
    pub body: Option<String>,
    pub at: i64,
    pub video_id: Option<i64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InboxAction {
    OpenVideo(i64),
}

pub fn show(
    ui: &mut Ui,
    theme: &UiTheme,
    lang: Lang,
    now: i64,
    items: &[InboxItem],
    icons: Option<&Icons>,
) -> Option<InboxAction> {
    let mut action = None;
    let available = ui.available_rect_before_wrap();
    let width = available.width().min(560.0);
    let column = Rect::from_center_size(available.center(), vec2(width, available.height()));
    let mut column_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(column)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );

    egui::ScrollArea::vertical().show(&mut column_ui, |ui| {
        ui.add_space(10.0);
        if items.is_empty() {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(tr(lang, Text::InboxEmpty))
                        .size(theme::FONT_BODY)
                        .color(theme.text_dim),
                );
            });
            return;
        }

        for item in items {
            let (rect, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
            if response.hovered() {
                ui.painter()
                    .rect_filled(rect, theme::RADIUS_MD, theme.surface);
            }

            let icon_center = pos2(rect.min.x + 22.0, rect.center().y);
            match item.kind {
                InboxKind::Like => draw_texture(ui, icons, IconKind::Heart, icon_center, theme.red),
                InboxKind::Comment => {
                    draw_texture(ui, icons, IconKind::Comment, icon_center, theme.text)
                }
                InboxKind::Follow => draw_person(ui, icon_center, theme.cyan),
            }

            let title = match item.kind {
                InboxKind::Like => format!("@{} {}", item.author, tr(lang, Text::NotifLike)),
                InboxKind::Comment => format!("@{} {}", item.author, tr(lang, Text::NotifComment)),
                InboxKind::Follow => format!("@{} {}", item.author, tr(lang, Text::NotifFollow)),
            };
            ui.painter().text(
                pos2(rect.min.x + 48.0, rect.center().y - 9.0),
                egui::Align2::LEFT_CENTER,
                title,
                theme::Theme::bold(theme::FONT_SMALL),
                theme.text,
            );
            if let Some(body) = &item.body {
                ui.painter().text(
                    pos2(rect.min.x + 48.0, rect.center().y + 10.0),
                    egui::Align2::LEFT_CENTER,
                    body,
                    theme::Theme::font(theme::FONT_SMALL),
                    theme.text_dim,
                );
            }
            ui.painter().text(
                pos2(rect.max.x - 12.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                short_age(now - item.at, lang),
                theme::Theme::font(theme::FONT_SMALL),
                theme.text_dim,
            );

            if response.clicked() {
                if let Some(video_id) = item.video_id {
                    action = Some(InboxAction::OpenVideo(video_id));
                }
            }
        }
        ui.add_space(20.0);
    });

    action
}

fn draw_texture(
    ui: &mut Ui,
    icons: Option<&Icons>,
    kind: IconKind,
    center: egui::Pos2,
    color: Color32,
) {
    if let Some(texture) = icons.and_then(|icons| icons.texture(kind).map(|texture| texture.id())) {
        ui.painter().image(
            texture,
            Rect::from_center_size(center, vec2(22.0, 22.0)),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            color,
        );
    } else {
        ui.painter().circle_filled(center, 7.0, color);
    }
}

/// Простая фигурка человека для подписки.
fn draw_person(ui: &mut Ui, center: egui::Pos2, color: Color32) {
    let stroke = Stroke::new(1.8, color);
    ui.painter()
        .circle_stroke(pos2(center.x, center.y - 4.0), 4.0, stroke);
    ui.painter().add(egui::Shape::line(
        vec![
            pos2(center.x - 7.0, center.y + 8.0),
            pos2(center.x - 5.0, center.y + 2.0),
            pos2(center.x + 5.0, center.y + 2.0),
            pos2(center.x + 7.0, center.y + 8.0),
        ],
        stroke,
    ));
}

fn short_age(seconds: i64, lang: Lang) -> String {
    let seconds = seconds.max(0);
    let (value, unit) = match seconds {
        0..=59 => (seconds, "с"),
        60..=3599 => (seconds / 60, "м"),
        3600..=86_399 => (seconds / 3600, "ч"),
        _ => (seconds / 86_400, "дн"),
    };
    if lang == Lang::En {
        let unit = match unit {
            "с" => "s",
            "м" => "m",
            "ч" => "h",
            _ => "d",
        };
        format!("{value}{unit}")
    } else {
        format!("{value} {unit}")
    }
}
