//! Поиск: авторы по нику и видео по подписи. Звуки и хештеги отдельными
//! страницами появятся, когда звуки начнут храниться в базе.

use egui::{Color32, Rect, RichText, Sense, TextEdit, Ui, pos2, vec2};
use westfolk_core::Theme;

use crate::i18n::{Lang, Text, theme_text, tr};
use crate::theme::{self, Theme as UiTheme};

#[derive(Clone, Debug)]
pub struct SearchAuthor {
    pub id: i64,
    pub name: String,
    pub followers: i64,
    pub avatar: [u8; 3],
}

#[derive(Clone, Debug)]
pub struct SearchVideo {
    pub id: i64,
    pub caption: String,
    pub theme: Theme,
    pub duration_ms: u32,
}

#[derive(Clone, Debug, Default)]
pub struct SearchView {
    pub query: String,
    pub authors: Vec<SearchAuthor>,
    pub videos: Vec<SearchVideo>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SearchAction {
    OpenAuthor(i64),
    OpenVideo(i64),
    OpenTag(String),
}

/// Возвращает, изменился ли запрос, и что выбрал пользователь.
pub fn show(
    ui: &mut Ui,
    theme: &UiTheme,
    lang: Lang,
    view: &mut SearchView,
) -> (bool, Option<SearchAction>) {
    let mut action = None;
    let available = ui.available_rect_before_wrap();
    let width = available.width().min(560.0);
    let column = Rect::from_center_size(available.center(), vec2(width, available.height()));
    let mut column_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(column)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );

    let mut changed = false;
    egui::ScrollArea::vertical().show(&mut column_ui, |ui| {
        ui.add_space(10.0);
        let edit = ui.add(
            TextEdit::singleline(&mut view.query)
                .hint_text(tr(lang, Text::SearchHint))
                .desired_width(ui.available_width()),
        );
        changed = edit.changed();

        ui.add_space(12.0);

        if view.query.trim().is_empty() {
            ui.label(
                RichText::new(tr(lang, Text::SearchHint))
                    .size(theme::FONT_SMALL)
                    .color(theme.text_dim),
            );
            return;
        }

        let tag = view.query.trim().trim_start_matches('#').to_lowercase();
        if view.query.trim().starts_with('#') && !tag.is_empty() {
            let (rect, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
            if response.hovered() {
                ui.painter()
                    .rect_filled(rect, theme::RADIUS_MD, theme.surface);
            }
            ui.painter().text(
                pos2(rect.min.x + 12.0, rect.center().y - 8.0),
                egui::Align2::LEFT_CENTER,
                format!("#{tag}"),
                theme::Theme::bold(theme::FONT_BODY),
                theme.text,
            );
            ui.painter().text(
                pos2(rect.min.x + 12.0, rect.center().y + 10.0),
                egui::Align2::LEFT_CENTER,
                tr(lang, Text::Hashtag),
                theme::Theme::font(theme::FONT_SMALL),
                theme.text_dim,
            );
            if response.clicked() {
                action = Some(SearchAction::OpenTag(tag.clone()));
            }
            ui.add_space(8.0);
        }

        if view.authors.is_empty() && view.videos.is_empty() {
            ui.label(
                RichText::new(tr(lang, Text::NothingFound))
                    .size(theme::FONT_BODY)
                    .color(theme.text_dim),
            );
            return;
        }

        if !view.authors.is_empty() {
            ui.label(
                RichText::new(tr(lang, Text::Authors))
                    .size(theme::FONT_BODY)
                    .color(theme.text),
            );
            ui.add_space(4.0);
            for author in &view.authors {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
                if response.hovered() {
                    ui.painter()
                        .rect_filled(rect, theme::RADIUS_MD, theme.surface);
                }
                let avatar =
                    Color32::from_rgb(author.avatar[0], author.avatar[1], author.avatar[2]);
                ui.painter()
                    .circle_filled(pos2(rect.min.x + 24.0, rect.center().y), 18.0, avatar);
                ui.painter().text(
                    pos2(rect.min.x + 52.0, rect.center().y - 8.0),
                    egui::Align2::LEFT_CENTER,
                    format!("@{}", author.name),
                    theme::Theme::bold(theme::FONT_BODY),
                    theme.text,
                );
                ui.painter().text(
                    pos2(rect.min.x + 52.0, rect.center().y + 10.0),
                    egui::Align2::LEFT_CENTER,
                    format!("{}: {}", tr(lang, Text::Followers), author.followers),
                    theme::Theme::font(theme::FONT_SMALL),
                    theme.text_dim,
                );
                if response.clicked() {
                    action = Some(SearchAction::OpenAuthor(author.id));
                }
            }
            ui.add_space(12.0);
        }

        if !view.videos.is_empty() {
            ui.label(
                RichText::new(tr(lang, Text::Videos))
                    .size(theme::FONT_BODY)
                    .color(theme.text),
            );
            ui.add_space(4.0);
            for video in &view.videos {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
                if response.hovered() {
                    ui.painter()
                        .rect_filled(rect, theme::RADIUS_MD, theme.surface);
                }
                let badge = Rect::from_min_size(
                    pos2(rect.min.x + 10.0, rect.center().y - 9.0),
                    vec2(56.0, 18.0),
                );
                ui.painter()
                    .rect_filled(badge, theme::RADIUS_PILL, theme.surface_raised);
                ui.painter().text(
                    badge.center(),
                    egui::Align2::CENTER_CENTER,
                    tr(lang, theme_text(video.theme)),
                    theme::Theme::font(9.0),
                    theme.text_dim,
                );
                ui.painter().text(
                    pos2(rect.min.x + 76.0, rect.center().y - 7.0),
                    egui::Align2::LEFT_CENTER,
                    &video.caption,
                    theme::Theme::font(theme::FONT_SMALL),
                    theme.text,
                );
                ui.painter().text(
                    pos2(rect.min.x + 76.0, rect.center().y + 10.0),
                    egui::Align2::LEFT_CENTER,
                    format!("{} c", video.duration_ms / 1000),
                    theme::Theme::font(9.0),
                    theme.text_dim,
                );
                if response.clicked() {
                    action = Some(SearchAction::OpenVideo(video.id));
                }
            }
        }

        ui.add_space(20.0);
    });
    (changed, action)
}
