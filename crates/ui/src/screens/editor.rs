//! Редактор: живое превью и параметры будущего видео.
//!
//! Пока один слой: тема, палитра, длительность и параметры генератора. Слои и
//! таймлайн — следующий шаг.

use egui::{Color32, Rect, RichText, Sense, Ui, vec2};
use westfolk_core::{Theme, VideoParams};

use crate::i18n::{Lang, Text, theme_text, tr};
use crate::screens::FeedFrame;
use crate::theme::{self, Theme as UiTheme};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EditorAction {
    Publish,
}

pub fn show(
    ui: &mut Ui,
    theme: &UiTheme,
    lang: Lang,
    params: &mut VideoParams,
    frame: Option<FeedFrame>,
) -> Option<EditorAction> {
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
        // Превью: та же вертикаль, что в ленте, но меньше.
        let preview_height = (ui.available_height() * 0.38).clamp(160.0, 360.0);
        let preview_width = preview_height * 9.0 / 16.0;
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), preview_height), Sense::hover());
        let image_rect = Rect::from_center_size(rect.center(), vec2(preview_width, preview_height));
        if let Some(frame) = frame {
            ui.painter().image(
                frame.texture,
                image_rect,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            ui.painter()
                .rect_filled(image_rect, theme::RADIUS_MD, theme.surface);
        }

        ui.add_space(10.0);

        ui.horizontal_wrapped(|ui| {
            for candidate in Theme::ALL {
                let selected = params.theme == candidate;
                let button = egui::Button::new(
                    RichText::new(tr(lang, theme_text(candidate)))
                        .size(theme::FONT_SMALL)
                        .color(if selected { theme.bg } else { theme.text }),
                )
                .fill(if selected { theme.text } else { theme.surface })
                .corner_radius(theme::RADIUS_PILL);
                if ui.add(button).clicked() {
                    params.theme = candidate;
                }
            }
        });

        ui.add_space(8.0);
        slider(
            ui,
            theme,
            lang,
            Text::Hue,
            &mut params.palette.base_hue,
            0.0..=1.0,
        );
        slider(
            ui,
            theme,
            lang,
            Text::Spread,
            &mut params.palette.spread,
            0.0..=1.0,
        );
        slider(
            ui,
            theme,
            lang,
            Text::Saturation,
            &mut params.palette.saturation,
            0.0..=1.0,
        );
        slider(
            ui,
            theme,
            lang,
            Text::Lightness,
            &mut params.palette.lightness,
            0.0..=1.0,
        );

        let mut seconds = params.duration_ms / 1000;
        if value_row(ui, theme, lang, Text::Duration, |ui| {
            ui.add(egui::DragValue::new(&mut seconds).range(5..=180).speed(1.0))
                .changed()
        }) {
            params.duration_ms = seconds * 1000;
        }

        ui.add_space(8.0);
        match params.theme {
            Theme::Noise => {
                let noise = &mut params.noise;
                slider(ui, theme, lang, Text::Scale, &mut noise.scale, 0.6..=6.0);
                slider(ui, theme, lang, Text::Warp, &mut noise.warp, 0.0..=1.2);
                slider(ui, theme, lang, Text::Speed, &mut noise.speed, 0.04..=0.35);
                slider(
                    ui,
                    theme,
                    lang,
                    Text::Contrast,
                    &mut noise.contrast,
                    0.7..=1.6,
                );
                let mut octaves = noise.octaves;
                if value_row(ui, theme, lang, Text::Octaves, |ui| {
                    ui.add(egui::DragValue::new(&mut octaves).range(1..=6))
                        .changed()
                }) {
                    noise.octaves = octaves;
                }
            }
            Theme::Geometry => {
                let geometry = &mut params.geometry;
                let mut symmetry = geometry.symmetry;
                if value_row(ui, theme, lang, Text::Symmetry, |ui| {
                    ui.add(egui::DragValue::new(&mut symmetry).range(2..=12))
                        .changed()
                }) {
                    geometry.symmetry = symmetry;
                }
                slider(ui, theme, lang, Text::Rings, &mut geometry.rings, 1.0..=9.0);
                slider(ui, theme, lang, Text::Speed, &mut geometry.spin, 0.05..=0.8);
                slider(
                    ui,
                    theme,
                    lang,
                    Text::Weight,
                    &mut geometry.weight,
                    0.05..=1.0,
                );
                slider(ui, theme, lang, Text::Glow, &mut geometry.glow, 0.0..=1.0);
            }
            Theme::Fractals => {
                let fractals = &mut params.fractals;
                slider(ui, theme, lang, Text::Zoom, &mut fractals.zoom, 0.6..=2.4);
                slider(
                    ui,
                    theme,
                    lang,
                    Text::CenterX,
                    &mut fractals.center_x,
                    -0.6..=0.6,
                );
                slider(
                    ui,
                    theme,
                    lang,
                    Text::CenterY,
                    &mut fractals.center_y,
                    -0.6..=0.6,
                );
                let mut iterations = fractals.iterations;
                if value_row(ui, theme, lang, Text::Iterations, |ui| {
                    ui.add(egui::DragValue::new(&mut iterations).range(24..=192))
                        .changed()
                }) {
                    fractals.iterations = iterations;
                }
            }
            Theme::Morph => {
                let morph = &mut params.morph;
                let mut shapes = morph.shapes;
                if value_row(ui, theme, lang, Text::Shapes, |ui| {
                    ui.add(egui::DragValue::new(&mut shapes).range(2..=8))
                        .changed()
                }) {
                    morph.shapes = shapes;
                }
                slider(ui, theme, lang, Text::Speed, &mut morph.speed, 0.1..=0.8);
                slider(ui, theme, lang, Text::Warp, &mut morph.warp, 0.0..=1.0);
                slider(ui, theme, lang, Text::Glow, &mut morph.glow, 0.0..=1.0);
            }
        }

        ui.add_space(16.0);
        ui.vertical_centered(|ui| {
            let button = egui::Button::new(
                RichText::new(tr(lang, Text::Publish))
                    .size(theme::FONT_BODY)
                    .color(theme.bg),
            )
            .fill(theme.text)
            .corner_radius(theme::RADIUS_PILL)
            .min_size(vec2(180.0, 36.0));
            if ui.add(button).clicked() {
                action = Some(EditorAction::Publish);
            }
        });
        ui.add_space(24.0);
    });

    action
}

fn slider(
    ui: &mut Ui,
    theme: &UiTheme,
    lang: Lang,
    label: Text,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
) {
    value_row(ui, theme, lang, label, |ui| {
        ui.add(
            egui::DragValue::new(value)
                .range(range)
                .speed(0.01)
                .max_decimals(2),
        )
        .changed()
    });
}

fn value_row(
    ui: &mut Ui,
    theme: &UiTheme,
    lang: Lang,
    label: Text,
    control: impl FnOnce(&mut Ui) -> bool,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(tr(lang, label))
                .size(theme::FONT_SMALL)
                .color(theme.text_dim),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            changed = control(ui);
        });
    });
    changed
}
