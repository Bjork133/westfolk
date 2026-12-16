//! Экран настроек: язык, число активных авторов, период ключей, вкус, зерно.

use egui::{Align, Layout, Rect, RichText, Ui, UiBuilder, vec2};
use westfolk_core::{LangPref, Settings};

use crate::i18n::{Lang, Text, tr};
use crate::theme::{self, Theme};
use crate::widgets;

/// Возвращает `true`, если пользователь что-то изменил — тогда вызывающий
/// сохраняет настройки в базу.
pub fn show(
    ui: &mut Ui,
    theme: &Theme,
    lang: Lang,
    settings: &mut Settings,
    seed_hex: &str,
    epoch: i64,
) -> bool {
    let mut changed = false;
    let available = ui.available_rect_before_wrap();
    let width = available.width().min(560.0);
    let column = Rect::from_center_size(available.center(), vec2(width, available.height()));

    let mut column_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(column)
            .layout(Layout::top_down(Align::Min)),
    );

    egui::ScrollArea::vertical().show(&mut column_ui, |ui| {
        ui.add_space(16.0);

        row(ui, theme, tr(lang, Text::Language), |ui| {
            for (pref, caption) in [
                (LangPref::Auto, tr(lang, Text::Auto)),
                (LangPref::Ru, Lang::Ru.code()),
                (LangPref::En, Lang::En.code()),
            ] {
                let selected = settings.lang == pref;
                let text = RichText::new(caption)
                    .size(theme::FONT_SMALL)
                    .color(if selected { theme.bg } else { theme.text });
                let button = egui::Button::new(text)
                    .fill(if selected { theme.text } else { theme.surface })
                    .corner_radius(theme::RADIUS_PILL)
                    .min_size(vec2(44.0, 26.0));
                if ui.add(button).clicked() && !selected {
                    settings.lang = pref;
                    changed = true;
                }
            }
        });

        ui.add_space(6.0);
        row(ui, theme, tr(lang, Text::ActiveAuthors), |ui| {
            changed |= ui
                .add(
                    egui::DragValue::new(&mut settings.n_active)
                        .range(1..=westfolk_core::settings::MAX_N_ACTIVE)
                        .speed(0.2),
                )
                .changed();
        });

        ui.add_space(6.0);
        row(ui, theme, tr(lang, Text::KeyPeriodHours), |ui| {
            let mut hours = settings.key_period_secs as f64 / 3600.0;
            let response = ui.add(
                egui::DragValue::new(&mut hours)
                    .range(1.0..=720.0)
                    .speed(0.25)
                    .max_decimals(1),
            );
            if response.changed() {
                settings.key_period_secs = (hours * 3600.0).round() as u64;
                changed = true;
            }
        });

        ui.add_space(24.0);
        row(ui, theme, tr(lang, Text::Smoothness), |ui| {
            changed |= ui
                .add(
                    egui::DragValue::new(&mut settings.smoothness)
                        .range(0.0..=1.0)
                        .speed(0.02)
                        .max_decimals(2),
                )
                .changed();
        });
        ui.add_space(2.0);
        ui.label(
            RichText::new(tr(lang, Text::SmoothnessHint))
                .size(theme::FONT_SMALL)
                .color(theme.text_dim),
        );

        ui.add_space(6.0);
        row(ui, theme, tr(lang, Text::EnglishChance), |ui| {
            let mut percent = (settings.english_chance * 100.0).round();
            let response = ui.add(
                egui::DragValue::new(&mut percent)
                    .range(0.0..=100.0)
                    .speed(1.0)
                    .max_decimals(0),
            );
            if response.changed() {
                settings.english_chance = percent / 100.0;
                changed = true;
            }
        });

        ui.add_space(24.0);
        row(ui, theme, tr(lang, Text::Volume), |ui| {
            changed |= ui
                .add(
                    egui::DragValue::new(&mut settings.volume)
                        .range(0.0..=1.0)
                        .speed(0.02)
                        .max_decimals(2),
                )
                .changed();
        });

        ui.add_space(24.0);
        ui.label(
            RichText::new(tr(lang, Text::Taste))
                .size(theme::FONT_BODY)
                .color(theme.text),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(tr(lang, Text::TasteHint))
                .size(theme::FONT_SMALL)
                .color(theme.text_dim),
        );
        ui.add_space(10.0);
        changed |= widgets::taste_square(ui, theme, lang, &mut settings.taste);

        ui.add_space(24.0);
        ui.label(
            RichText::new(tr(lang, Text::Seed))
                .size(theme::FONT_BODY)
                .color(theme.text),
        );
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(
                RichText::new(seed_hex)
                    .monospace()
                    .size(11.0)
                    .color(theme.text_dim),
            )
            .selectable(true)
            .wrap(),
        );

        ui.add_space(12.0);
        ui.label(
            RichText::new(format!("{}: {epoch}", tr(lang, Text::Epoch)))
                .size(theme::FONT_SMALL)
                .color(theme.text_dim),
        );

        ui.add_space(24.0);
        ui.label(
            RichText::new(format!(
                "westfolk {} {}",
                env!("CARGO_PKG_VERSION"),
                tr(lang, Text::Version)
            ))
            .size(theme::FONT_SMALL)
            .color(theme.text_dim),
        );
        ui.add_space(24.0);
    });

    changed
}

fn row(ui: &mut Ui, theme: &Theme, label: &str, control: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .size(theme::FONT_BODY)
                .color(theme.text_dim),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), control);
    });
}
