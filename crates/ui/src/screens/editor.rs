//! Редактор: живое превью, до трёх слоёв с прозрачностью и публикация.
//!
//! Таймлайн и собственный звук — следующий шаг.

use egui::{Color32, Rect, RichText, Sense, Ui, vec2};
use westfolk_core::{Layer, MAX_LAYERS, SoundRecipe, VideoParams, WorldSeed};

use crate::i18n::{Lang, Text, theme_text, tr};
use crate::screens::FeedFrame;
use crate::theme::{self, Theme as UiTheme};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EditorAction {
    Publish,
    PreviewSound,
}

/// Состояние редактора: слои и выбранный слой.
#[derive(Clone, Debug)]
pub struct EditorState {
    pub layers: Vec<Layer>,
    pub selected: usize,
    pub sound: SoundRecipe,
    /// Правки применяются ко второму ключу слоя, если он есть.
    pub edit_end: bool,
}

impl EditorState {
    pub fn from_params(params: VideoParams) -> Self {
        let sound = SoundRecipe::from_key(&WorldSeed::random().key());
        Self {
            layers: vec![Layer::new(params, 1.0)],
            selected: 0,
            sound,
            edit_end: false,
        }
    }

    pub fn selected_mut(&mut self) -> Option<&mut Layer> {
        let index = self.selected.min(self.layers.len().saturating_sub(1));
        self.layers.get_mut(index)
    }
}

pub fn show(
    ui: &mut Ui,
    theme: &UiTheme,
    lang: Lang,
    state: &mut EditorState,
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
        let preview_height = (ui.available_height() * 0.32).clamp(150.0, 320.0);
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

        ui.add_space(8.0);
        layer_bar(ui, theme, lang, state);

        ui.add_space(6.0);
        let mut remove_after = None;
        let mut edit_end_local = state.edit_end;
        if let Some(layer) = state.selected_mut() {
            slider(
                ui,
                theme,
                lang,
                Text::Opacity,
                &mut layer.opacity,
                0.0..=1.0,
            );

            let duration = layer.params.duration_ms;
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr(lang, Text::Timeline))
                    .size(theme::FONT_SMALL)
                    .color(theme.text_dim),
            );
            let mut start = layer.start_ms as f32 / 1000.0;
            let start_max = (duration as f32 / 1000.0).max(1.0);
            if value_row(ui, theme, lang, Text::Start, |ui| {
                ui.add(
                    egui::DragValue::new(&mut start)
                        .range(0.0..=start_max)
                        .speed(0.1)
                        .max_decimals(1),
                )
                .changed()
            }) {
                layer.start_ms = (start * 1000.0).max(0.0) as u32;
            }

            let mut until_end = layer.end_ms.is_none();
            if ui
                .checkbox(&mut until_end, tr(lang, Text::UntilEnd))
                .changed()
            {
                layer.end_ms = if until_end { None } else { Some(duration) };
            }
            if layer.end_ms.is_some() {
                let mut end = layer.end_ms.unwrap_or(duration) as f32 / 1000.0;
                if value_row(ui, theme, lang, Text::End, |ui| {
                    ui.add(
                        egui::DragValue::new(&mut end)
                            .range(0.0..=start_max)
                            .speed(0.1)
                            .max_decimals(1),
                    )
                    .changed()
                }) {
                    layer.end_ms = Some((end * 1000.0).max(0.0) as u32);
                }
            }

            let mut fade = layer.fade_ms as f32 / 1000.0;
            if value_row(ui, theme, lang, Text::Fade, |ui| {
                ui.add(
                    egui::DragValue::new(&mut fade)
                        .range(0.0..=5.0)
                        .speed(0.05)
                        .max_decimals(1),
                )
                .changed()
            }) {
                layer.fade_ms = (fade * 1000.0).max(0.0) as u32;
            }

            let mut end_on = layer.end_params.is_some();
            if ui.checkbox(&mut end_on, tr(lang, Text::EndKey)).changed() {
                layer.end_params = if end_on { Some(layer.params) } else { None };
                if !end_on {
                    edit_end_local = false;
                }
            }
            if layer.end_params.is_some() {
                ui.checkbox(&mut edit_end_local, tr(lang, Text::EditEnd));
            }
            let use_end = edit_end_local && layer.end_params.is_some();
            let params: &mut VideoParams = if use_end {
                layer.end_params.as_mut().expect("ключ конца есть")
            } else {
                &mut layer.params
            };

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for candidate in westfolk_core::Theme::ALL {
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

            ui.add_space(6.0);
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

            ui.add_space(6.0);
            theme_params(ui, theme, lang, params);

            if state.layers.len() > 1 && ui.button(tr(lang, Text::RemoveLayer)).clicked() {
                remove_after = Some(state.selected);
            }
        }
        state.edit_end = edit_end_local;
        if let Some(index) = remove_after {
            state.layers.remove(index);
            state.selected = state.selected.min(state.layers.len().saturating_sub(1));
        }

        ui.add_space(12.0);
        ui.label(
            RichText::new(tr(lang, Text::Sound))
                .size(theme::FONT_BODY)
                .color(theme.text),
        );
        slider(
            ui,
            theme,
            lang,
            Text::Root,
            &mut state.sound.root_hz,
            55.0..=180.0,
        );
        slider(
            ui,
            theme,
            lang,
            Text::Tempo,
            &mut state.sound.tempo_bpm,
            64.0..=148.0,
        );
        slider(
            ui,
            theme,
            lang,
            Text::Brightness,
            &mut state.sound.brightness,
            0.0..=1.0,
        );
        slider(
            ui,
            theme,
            lang,
            Text::NoiseLevel,
            &mut state.sound.noise,
            0.0..=1.0,
        );
        slider(ui, theme, lang, Text::Pad, &mut state.sound.pad, 0.0..=1.0);

        let mut waveform = state.sound.waveform as u32;
        if value_row(ui, theme, lang, Text::Waveform, |ui| {
            ui.add(egui::DragValue::new(&mut waveform).range(0..=3))
                .changed()
        }) {
            state.sound.waveform = waveform as u8;
        }
        let mut arp = state.sound.arp as u32;
        if value_row(ui, theme, lang, Text::Arp, |ui| {
            ui.add(egui::DragValue::new(&mut arp).range(0..=3))
                .changed()
        }) {
            state.sound.arp = arp as u8;
        }

        ui.add_space(6.0);
        ui.vertical_centered(|ui| {
            let listen = egui::Button::new(
                RichText::new(tr(lang, Text::Listen))
                    .size(theme::FONT_SMALL)
                    .color(theme.text),
            )
            .fill(theme.surface)
            .corner_radius(theme::RADIUS_PILL);
            if ui.add(listen).clicked() {
                action = Some(EditorAction::PreviewSound);
            }
        });

        ui.add_space(14.0);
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

fn layer_bar(ui: &mut Ui, theme: &UiTheme, lang: Lang, state: &mut EditorState) {
    ui.horizontal_wrapped(|ui| {
        for index in 0..state.layers.len() {
            let selected = state.selected == index;
            let label = format!("{} {}", tr(lang, Text::Layer), index + 1);
            let button = egui::Button::new(
                RichText::new(label)
                    .size(theme::FONT_SMALL)
                    .color(if selected { theme.bg } else { theme.text }),
            )
            .fill(if selected { theme.text } else { theme.surface })
            .corner_radius(theme::RADIUS_PILL);
            if ui.add(button).clicked() {
                state.selected = index;
            }
        }

        if state.layers.len() < MAX_LAYERS {
            let add =
                egui::Button::new(RichText::new("+").size(theme::FONT_BODY).color(theme.text))
                    .fill(theme.surface)
                    .corner_radius(theme::RADIUS_PILL);
            if ui.add(add).clicked() {
                let key = westfolk_core::WorldSeed::random().key();
                state
                    .layers
                    .push(Layer::new(VideoParams::from_key(&key), 0.6));
                state.selected = state.layers.len() - 1;
            }
        }
    });
}

fn theme_params(ui: &mut Ui, theme: &UiTheme, lang: Lang, params: &mut VideoParams) {
    match params.theme {
        westfolk_core::Theme::Noise => {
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
        westfolk_core::Theme::Geometry => {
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
        westfolk_core::Theme::Fractals => {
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
        westfolk_core::Theme::Morph => {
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
