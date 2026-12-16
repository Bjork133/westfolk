//! Оболочка приложения: верхние вкладки ленты, нижняя панель, кнопка создания.
//!
//! Свои виджеты рисуются на painter'е, а не собираются из стандартных кнопок
//! egui: так держится сетка TikTok без «родных» рамок и отступов.

use egui::{Align2, Color32, CornerRadius, Id, Rect, Sense, Stroke, pos2, vec2};

use crate::i18n::{Lang, Text, tr};
use crate::theme::{self, Theme};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FeedTab {
    ForYou,
    Following,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nav {
    Home,
    Friends,
    Create,
    Inbox,
    Profile,
}

pub struct Shell {
    pub lang: Lang,
    pub tab: FeedTab,
    pub nav: Nav,
}

impl Shell {
    pub fn new(lang: Lang) -> Self {
        Self {
            lang,
            tab: FeedTab::ForYou,
            nav: Nav::Home,
        }
    }
}

pub fn show(ui: &mut egui::Ui, shell: &mut Shell) {
    let theme = theme::DARK;
    {
        egui::Panel::top("westfolk_tabs")
            .exact_size(theme::TAB_BAR_HEIGHT)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| top_bar(ui, &theme, shell));

        egui::Panel::bottom("westfolk_nav")
            .exact_size(theme::NAV_BAR_HEIGHT)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| bottom_bar(ui, &theme, shell));

        egui::CentralPanel::default().show(ui, |ui| body(ui, &theme, shell));
    }
}

fn top_bar(ui: &mut egui::Ui, theme: &Theme, shell: &mut Shell) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::TAB_BAR_HEIGHT),
        Sense::hover(),
    );
    let lang = shell.lang;
    let font = theme::Theme::font(theme::FONT_TAB);

    let you = tr(lang, Text::ForYou);
    let following = tr(lang, Text::Following);
    let you_color = if shell.tab == FeedTab::ForYou {
        theme.text
    } else {
        theme.text_dim
    };
    let following_color = if shell.tab == FeedTab::Following {
        theme.text
    } else {
        theme.text_dim
    };

    let you_galley = ui
        .painter()
        .layout_no_wrap(you.to_owned(), font.clone(), you_color);
    let following_galley = ui
        .painter()
        .layout_no_wrap(following.to_owned(), font, following_color);

    let gap = 28.0;
    let total = you_galley.size().x + gap + following_galley.size().x;
    let start_x = rect.center().x - total / 2.0;
    let center_y = rect.center().y;

    let you_rect = Rect::from_min_size(
        pos2(start_x, center_y - you_galley.size().y / 2.0),
        you_galley.size(),
    );
    let following_rect = Rect::from_min_size(
        pos2(
            start_x + you_galley.size().x + gap,
            center_y - following_galley.size().y / 2.0,
        ),
        following_galley.size(),
    );

    let you_response = ui.interact(you_rect, Id::unique("westfolk_tab_for_you"), Sense::click());
    let following_response = ui.interact(
        following_rect,
        Id::unique("westfolk_tab_following"),
        Sense::click(),
    );

    ui.painter()
        .galley(you_rect.min, you_galley.clone(), theme.text);
    ui.painter()
        .galley(following_rect.min, following_galley.clone(), theme.text);

    let active_rect = if shell.tab == FeedTab::ForYou {
        you_rect
    } else {
        following_rect
    };
    ui.painter().rect_filled(
        Rect::from_min_size(
            pos2(active_rect.center().x - 12.0, rect.max.y - 4.0),
            vec2(24.0, 2.0),
        ),
        CornerRadius::same(1),
        theme.text,
    );

    if you_response.clicked() {
        shell.tab = FeedTab::ForYou;
    }
    if following_response.clicked() {
        shell.tab = FeedTab::Following;
    }

    // Переключатель языка живёт в оболочке до появления экрана настроек.
    let switch = Rect::from_min_size(pos2(rect.max.x - 36.0, center_y - 11.0), vec2(36.0, 22.0));
    let switch_response = ui.interact(switch, Id::unique("westfolk_lang"), Sense::click());
    ui.painter().text(
        switch.center(),
        Align2::CENTER_CENTER,
        lang.other_code(),
        theme::Theme::font(theme::FONT_SMALL),
        if switch_response.hovered() {
            theme.text
        } else {
            theme.text_dim
        },
    );
    if switch_response.clicked() {
        shell.lang = lang.toggled();
    }
}

fn bottom_bar(ui: &mut egui::Ui, theme: &Theme, shell: &mut Shell) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::NAV_BAR_HEIGHT),
        Sense::hover(),
    );
    let items = [
        Nav::Home,
        Nav::Friends,
        Nav::Create,
        Nav::Inbox,
        Nav::Profile,
    ];
    let cell_width = rect.width() / items.len() as f32;

    for (index, item) in items.iter().enumerate() {
        let cell = Rect::from_min_size(
            pos2(rect.min.x + cell_width * index as f32, rect.min.y),
            vec2(cell_width, rect.height()),
        );
        let response = ui.interact(cell, Id::unique(("westfolk_nav", index)), Sense::click());

        if *item == Nav::Create {
            create_button(ui, cell.center(), theme);
        } else {
            let label = tr(shell.lang, nav_text(*item));
            let color = if shell.nav == *item {
                theme.text
            } else {
                theme.text_dim
            };
            ui.painter().text(
                cell.center(),
                Align2::CENTER_CENTER,
                label,
                theme::Theme::font(theme::FONT_NAV),
                color,
            );
        }

        if response.clicked() {
            shell.nav = *item;
        }
    }
}

fn nav_text(nav: Nav) -> Text {
    match nav {
        Nav::Home => Text::Home,
        Nav::Friends => Text::Friends,
        Nav::Create => Text::Create,
        Nav::Inbox => Text::Inbox,
        Nav::Profile => Text::Profile,
    }
}

/// Кнопка создания: белый скруглённый прямоугольник с красной и циановой тенью.
fn create_button(ui: &mut egui::Ui, center: egui::Pos2, theme: &Theme) {
    let size = vec2(42.0, 28.0);
    let radius = CornerRadius::same(theme::RADIUS_MD);

    ui.painter().rect_filled(
        Rect::from_center_size(pos2(center.x - 2.5, center.y), size),
        radius,
        theme.cyan,
    );
    ui.painter().rect_filled(
        Rect::from_center_size(pos2(center.x + 2.5, center.y), size),
        radius,
        theme.red,
    );
    ui.painter()
        .rect_filled(Rect::from_center_size(center, size), radius, theme.text);

    let half = 7.0;
    let stroke = Stroke::new(2.0, Color32::BLACK);
    ui.painter().line_segment(
        [
            pos2(center.x - half, center.y),
            pos2(center.x + half, center.y),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            pos2(center.x, center.y - half),
            pos2(center.x, center.y + half),
        ],
        stroke,
    );
}

fn body(ui: &mut egui::Ui, theme: &Theme, shell: &mut Shell) {
    let available = ui.available_rect_before_wrap();
    let desktop = available.width() >= theme::DESKTOP_BREAKPOINT;
    let column_width = if desktop {
        theme::PHONE_WIDTH
    } else {
        available.width()
    };
    let column = Rect::from_center_size(
        available.center(),
        vec2(column_width.min(available.width()), available.height()),
    );

    let mut column_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(column)
            .layout(egui::Layout::top_down(egui::Align::Center)),
    );

    column_ui.add_space(48.0);
    column_ui.label(
        egui::RichText::new(tr(shell.lang, Text::ShellTitle))
            .size(theme::FONT_TITLE)
            .color(theme.text),
    );
    column_ui.add_space(8.0);

    if desktop {
        column_ui.label(
            egui::RichText::new(tr(shell.lang, Text::DesktopHint))
                .size(theme::FONT_SMALL)
                .color(theme.cyan),
        );
        column_ui.add_space(12.0);
    }

    column_ui.set_max_width(column_width.min(available.width()) - 48.0);
    column_ui.label(
        egui::RichText::new(tr(shell.lang, Text::ShellBody))
            .size(theme::FONT_BODY)
            .color(theme.text_dim),
    );
    column_ui.add_space(20.0);
    column_ui.label(
        egui::RichText::new(format!(
            "westfolk {} {}",
            env!("CARGO_PKG_VERSION"),
            tr(shell.lang, Text::Version)
        ))
        .size(theme::FONT_SMALL)
        .color(theme.text_dim),
    );
}
