//! Профиль автора и свой: шапка, счётчики, подписка и сетка видео.
//!
//! Плитки сетки пока рисуются градиентом палитры видео: живые кадры в сетке
//! появятся, когда у ленты будет атлас миниатюр.

use egui::{Align2, Color32, CornerRadius, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use westfolk_core::Theme;

use crate::i18n::{Lang, Text, theme_text, tr};
use crate::theme::{self, Theme as UiTheme};

#[derive(Clone, Debug)]
pub struct ProfileTile {
    pub theme: Theme,
    pub colors: [[u8; 3]; 3],
    pub duration_ms: u32,
}

#[derive(Clone, Debug)]
pub struct ProfileView {
    pub name: String,
    pub is_user: bool,
    pub avatar: [u8; 3],
    pub followers: i64,
    pub following: i64,
    pub likes: i64,
    pub following_author: bool,
    pub tiles: Vec<ProfileTile>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProfileAction {
    Follow,
}

pub fn show(ui: &mut Ui, theme: &UiTheme, lang: Lang, view: &ProfileView) -> Option<ProfileAction> {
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
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            let avatar = Color32::from_rgb(view.avatar[0], view.avatar[1], view.avatar[2]);
            let (rect, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 34.0, avatar);
            ui.painter().circle_stroke(
                rect.center(),
                34.0,
                Stroke::new(1.5, Color32::from_white_alpha(140)),
            );
        });

        ui.add_space(8.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(format!("@{}", view.name))
                    .size(theme::FONT_TITLE)
                    .color(theme.text),
            );
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let stats = [
                (view.followers, tr(lang, Text::Followers)),
                (view.following, tr(lang, Text::FollowingCount)),
                (view.likes, tr(lang, Text::Likes)),
            ];
            let cell = ui.available_width() / 3.0;
            for (value, label) in stats {
                ui.allocate_ui(vec2(cell, 44.0), |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(short_count(value))
                                .size(theme::FONT_TITLE)
                                .color(theme.text),
                        );
                        ui.label(
                            RichText::new(label)
                                .size(theme::FONT_SMALL)
                                .color(theme.text_dim),
                        );
                    });
                });
            }
        });

        ui.add_space(12.0);
        if !view.is_user {
            ui.vertical_centered(|ui| {
                let label = if view.following_author {
                    tr(lang, Text::Subscribed)
                } else {
                    tr(lang, Text::Subscribe)
                };
                let button = egui::Button::new(RichText::new(label).size(theme::FONT_BODY).color(
                    if view.following_author {
                        theme.text
                    } else {
                        theme.bg
                    },
                ))
                .fill(if view.following_author {
                    theme.surface_raised
                } else {
                    theme.text
                })
                .corner_radius(theme::RADIUS_PILL)
                .min_size(vec2(160.0, 34.0));
                if ui.add(button).clicked() {
                    action = Some(ProfileAction::Follow);
                }
            });
        } else {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(tr(lang, Text::Saved))
                        .size(theme::FONT_BODY)
                        .color(theme.text_dim),
                );
            });
        }

        ui.add_space(14.0);

        if view.tiles.is_empty() {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(tr(lang, Text::NoVideos))
                        .size(theme::FONT_BODY)
                        .color(theme.text_dim),
                );
            });
            return;
        }

        let gap = 3.0;
        let columns = 3;
        let tile = ((ui.available_width() - gap * (columns - 1) as f32) / columns as f32).max(60.0);
        for row in view.tiles.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for tile_data in row {
                    let (rect, _) = ui.allocate_exact_size(vec2(tile, tile * 1.3), Sense::hover());
                    draw_tile(ui, tile_data, rect, lang);
                }
            });
            ui.add_space(gap);
        }
        ui.add_space(20.0);
    });

    action
}

fn draw_tile(ui: &mut Ui, tile: &ProfileTile, rect: Rect, lang: Lang) {
    let bottom = Color32::from_rgb(tile.colors[0][0], tile.colors[0][1], tile.colors[0][2]);
    let top = Color32::from_rgb(tile.colors[2][0], tile.colors[2][1], tile.colors[2][2]);
    gradient(ui, rect, top, bottom);

    ui.painter().rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, Color32::from_white_alpha(24)),
        egui::StrokeKind::Inside,
    );

    ui.painter().text(
        pos2(rect.min.x + 6.0, rect.max.y - 6.0),
        Align2::LEFT_BOTTOM,
        tr(lang, theme_text(tile.theme)),
        crate::theme::Theme::font(9.0),
        Color32::from_white_alpha(220),
    );
    ui.painter().text(
        pos2(rect.max.x - 6.0, rect.max.y - 6.0),
        Align2::RIGHT_BOTTOM,
        format!("{} c", tile.duration_ms / 1000),
        crate::theme::Theme::font(9.0),
        Color32::from_white_alpha(180),
    );
}

fn gradient(ui: &Ui, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    let index = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(index, index + 1, index + 2);
    mesh.add_triangle(index, index + 2, index + 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

fn short_count(value: i64) -> String {
    match value {
        0..=999 => value.to_string(),
        1_000..=999_999 => format!("{:.1}K", value as f64 / 1_000.0),
        _ => format!("{:.1}M", value as f64 / 1_000_000.0),
    }
}
