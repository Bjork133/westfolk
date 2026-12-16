//! Страница звука и страница хештега: заголовок, waveform и сетка видео.

use egui::{Align2, Color32, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use westfolk_core::Theme;

use crate::i18n::{Lang, Text, theme_text, tr};
use crate::theme::{self, Theme as UiTheme};

#[derive(Clone, Debug)]
pub struct CollectionTile {
    pub video_id: i64,
    pub theme: Theme,
    pub colors: [[u8; 3]; 3],
    pub duration_ms: u32,
}

#[derive(Clone, Debug)]
pub struct CollectionView {
    pub title: String,
    pub subtitle: String,
    pub waveform: Option<Vec<f32>>,
    pub tiles: Vec<CollectionTile>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CollectionAction {
    OpenVideo(i64),
}

pub fn show(
    ui: &mut Ui,
    theme: &UiTheme,
    lang: Lang,
    view: &CollectionView,
) -> Option<CollectionAction> {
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
        ui.label(
            RichText::new(&view.title)
                .size(theme::FONT_TITLE)
                .color(theme.text),
        );
        ui.label(
            RichText::new(&view.subtitle)
                .size(theme::FONT_SMALL)
                .color(theme.text_dim),
        );

        if let Some(peaks) = &view.waveform {
            ui.add_space(10.0);
            draw_waveform(ui, theme, peaks);
        }

        ui.add_space(14.0);
        if view.tiles.is_empty() {
            ui.label(
                RichText::new(tr(lang, Text::NoVideos))
                    .size(theme::FONT_BODY)
                    .color(theme.text_dim),
            );
            return;
        }

        let gap = 3.0;
        let columns = 3;
        let tile = ((ui.available_width() - gap * (columns - 1) as f32) / columns as f32).max(60.0);
        for row in view.tiles.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for item in row {
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(tile, tile * 1.3), Sense::click());
                    draw_tile(ui, item, rect, lang);
                    if response.clicked() {
                        action = Some(CollectionAction::OpenVideo(item.video_id));
                    }
                }
            });
            ui.add_space(gap);
        }
        ui.add_space(20.0);
    });

    action
}

fn draw_waveform(ui: &mut Ui, theme: &UiTheme, peaks: &[f32]) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
    let bars = peaks.len().max(1);
    let width = rect.width() / bars as f32;
    for (index, peak) in peaks.iter().enumerate() {
        let height = (peak * rect.height()).max(1.0);
        let x = rect.min.x + index as f32 * width;
        let bar = Rect::from_min_max(
            pos2(x, rect.center().y - height / 2.0),
            pos2(x + width * 0.7, rect.center().y + height / 2.0),
        );
        ui.painter()
            .rect_filled(bar, theme::RADIUS_SM, theme.text_dim);
    }
}

fn draw_tile(ui: &mut Ui, tile: &CollectionTile, rect: Rect, lang: Lang) {
    let bottom = Color32::from_rgb(tile.colors[0][0], tile.colors[0][1], tile.colors[0][2]);
    let top = Color32::from_rgb(tile.colors[2][0], tile.colors[2][1], tile.colors[2][2]);
    gradient(ui, rect, top, bottom);
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::ZERO,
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
