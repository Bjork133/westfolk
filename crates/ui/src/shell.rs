//! Оболочка приложения: верхняя панель, нижняя навигация и переключение экранов.
//!
//! Свои виджеты рисуются на painter'е, а не собираются из стандартных кнопок
//! egui: так держится сетка TikTok без «родных» рамок и отступов.

use egui::{Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui, pos2, vec2};
use westfolk_core::Settings;

use crate::i18n::{self, Lang, Text, tr};
use crate::icons::Icons;
use crate::screens;
use crate::screens::collection::{CollectionAction, CollectionView};
use crate::screens::editor::{self, EditorAction, EditorState};
use crate::screens::inbox::{InboxAction, InboxItem};
use crate::screens::profile::{ProfileAction, ProfileView};
use crate::screens::search::{SearchAction, SearchView};
use crate::screens::{CommentView, CommentsSheet, FeedFrame, FeedResponse, ShareSheet};
use crate::theme::{self, Theme};
use crate::widgets;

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Feed,
    Settings,
    Profile,
    Editor,
    Search,
    Inbox,
    Collection,
}

pub struct Shell {
    pub screen: Screen,
    pub tab: FeedTab,
    pub nav: Nav,
}

impl Shell {
    pub fn new() -> Self {
        Self {
            screen: Screen::Feed,
            tab: FeedTab::ForYou,
            nav: Nav::Home,
        }
    }
}

impl Default for Shell {
    fn default() -> Self {
        Self::new()
    }
}

/// Итог кадра: изменились ли настройки и что пользователь сделал в ленте.
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub settings_changed: bool,
    pub feed: FeedResponse,
    pub nav_clicked: Option<Nav>,
    pub profile: Option<ProfileAction>,
    pub editor: Option<EditorAction>,
    pub search: Option<SearchAction>,
    pub inbox: Option<InboxAction>,
    pub collection: Option<CollectionAction>,
}

/// Всё, что приложение передаёт в кадр: данные мира и состояние оверлеев.
pub struct View<'a> {
    pub settings: &'a mut Settings,
    pub seed_hex: &'a str,
    pub epoch: i64,
    pub frame: Option<FeedFrame>,
    pub sheet: Option<&'a mut CommentsSheet>,
    pub profile: Option<&'a ProfileView>,
    pub icons: Option<&'a Icons>,
    pub editor: Option<&'a mut EditorState>,
    pub editor_frame: Option<FeedFrame>,
    pub search: Option<&'a mut SearchView>,
    pub inbox: Option<(&'a [InboxItem], i64)>,
    pub collection: Option<&'a CollectionView>,
    pub share: Option<&'a mut ShareSheet>,
    pub panel_comments: Option<&'a [CommentView]>,
}

/// Рисует кадр и возвращает то, на что приложению нужно отреагировать.
pub fn show(ui: &mut Ui, shell: &mut Shell, view: View<'_>) -> Outcome {
    let View {
        settings,
        seed_hex,
        epoch,
        frame,
        sheet,
        profile,
        icons,
        editor,
        editor_frame,
        search,
        inbox,
        collection,
        share,
        panel_comments,
    } = view;
    let theme = theme::DARK;
    let lang = i18n::resolve(settings.lang);
    let mut changed = false;
    let mut feed = FeedResponse::default();
    let mut nav_clicked = None;
    let mut profile_action = None;
    let mut editor_action = None;
    let mut search_action = None;
    let mut inbox_action = None;
    let mut collection_action = None;
    let wide = ui.available_width() >= theme::DESKTOP_BREAKPOINT;

    egui::Panel::top("westfolk_tabs")
        .exact_size(theme::TAB_BAR_HEIGHT)
        .show_separator_line(false)
        .frame(egui::Frame::NONE)
        .show(ui, |ui| match shell.screen {
            Screen::Feed => feed_top(ui, &theme, shell, lang),
            Screen::Settings => settings_top(ui, &theme, shell, lang),
            Screen::Profile => profile_top(ui, &theme, shell, lang),
            Screen::Editor => editor_top(ui, &theme, shell, lang),
            Screen::Search => search_top(ui, &theme, shell, lang),
            Screen::Inbox => inbox_top(ui, &theme, shell, lang),
            Screen::Collection => {
                let is_sound = collection
                    .map(|view| view.waveform.is_some())
                    .unwrap_or(true);
                collection_top(ui, &theme, shell, lang, is_sound);
            }
        });

    if wide && shell.screen == Screen::Feed {
        egui::Panel::left("westfolk_sidebar")
            .exact_size(200.0)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                nav_clicked = sidebar(ui, &theme, shell, lang);
            });

        egui::Panel::right("westfolk_comments_panel")
            .exact_size(300.0)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                comments_panel(ui, &theme, lang, panel_comments.unwrap_or(&[]));
            });
    }

    if !wide && matches!(shell.screen, Screen::Feed | Screen::Profile | Screen::Inbox) {
        egui::Panel::bottom("westfolk_nav")
            .exact_size(theme::NAV_BAR_HEIGHT)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| nav_clicked = bottom_bar(ui, &theme, shell, lang));
    }

    egui::CentralPanel::default().show(ui, |ui| match shell.screen {
        Screen::Feed => feed = screens::feed::show(ui, &theme, lang, frame, sheet, share, icons),
        Screen::Settings => {
            changed = screens::settings::show(ui, &theme, lang, settings, seed_hex, epoch);
        }
        Screen::Profile => {
            if let Some(view) = profile {
                profile_action = screens::profile::show(ui, &theme, lang, view);
            }
        }
        Screen::Editor => {
            if let Some(state) = editor {
                editor_action = editor::show(ui, &theme, lang, state, editor_frame);
            }
        }
        Screen::Search => {
            if let Some(view) = search {
                let (_, action) = screens::search::show(ui, &theme, lang, view);
                search_action = action;
            }
        }
        Screen::Inbox => {
            if let Some((items, now)) = inbox {
                inbox_action = screens::inbox::show(ui, &theme, lang, now, items, icons);
            }
        }
        Screen::Collection => {
            if let Some(view) = collection {
                collection_action = screens::collection::show(ui, &theme, lang, view);
            }
        }
    });

    Outcome {
        settings_changed: changed,
        feed,
        nav_clicked,
        profile: profile_action,
        editor: editor_action,
        search: search_action,
        inbox: inbox_action,
        collection: collection_action,
    }
}

fn feed_top(ui: &mut Ui, theme: &Theme, shell: &mut Shell, lang: Lang) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::TAB_BAR_HEIGHT),
        Sense::hover(),
    );

    let font = theme::Theme::font(theme::FONT_TAB);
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

    let you_galley =
        ui.painter()
            .layout_no_wrap(tr(lang, Text::ForYou).to_owned(), font.clone(), you_color);
    let following_galley =
        ui.painter()
            .layout_no_wrap(tr(lang, Text::Following).to_owned(), font, following_color);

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

    let you_response = ui.interact(
        you_rect,
        egui::Id::unique("westfolk_tab_for_you"),
        Sense::click(),
    );
    let following_response = ui.interact(
        following_rect,
        egui::Id::unique("westfolk_tab_following"),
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

    let search_rect = Rect::from_center_size(pos2(rect.max.x - 56.0, center_y), vec2(28.0, 28.0));
    if widgets::search_button(ui, search_rect, theme).clicked() {
        shell.screen = Screen::Search;
    }

    let menu_rect = Rect::from_center_size(pos2(rect.max.x - 22.0, center_y), vec2(28.0, 28.0));
    if widgets::menu_button(ui, menu_rect, theme).clicked() {
        shell.screen = Screen::Settings;
    }
}

fn sidebar(ui: &mut Ui, theme: &Theme, shell: &mut Shell, lang: Lang) -> Option<Nav> {
    let mut clicked = None;
    let items = [
        (Nav::Home, tr(lang, Text::Home)),
        (Nav::Friends, tr(lang, Text::Search)),
        (Nav::Create, tr(lang, Text::Create)),
        (Nav::Inbox, tr(lang, Text::Inbox)),
        (Nav::Profile, tr(lang, Text::Profile)),
    ];
    for (nav, label) in items {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
        if response.hovered() {
            ui.painter()
                .rect_filled(rect, theme::RADIUS_MD, theme.surface);
        }
        let color = if shell.nav == nav {
            theme.text
        } else {
            theme.text_dim
        };
        ui.painter().text(
            pos2(rect.min.x + 14.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            theme::Theme::bold(theme::FONT_BODY),
            color,
        );
        if response.clicked() {
            shell.nav = nav;
            clicked = Some(nav);
        }
    }
    clicked
}

fn comments_panel(ui: &mut Ui, theme: &Theme, lang: Lang, comments: &[CommentView]) {
    ui.add_space(16.0);
    ui.label(
        egui::RichText::new(tr(lang, Text::Comments))
            .size(theme::FONT_BODY)
            .color(theme.text),
    );
    ui.add_space(8.0);
    if comments.is_empty() {
        ui.label(
            egui::RichText::new(tr(lang, Text::NoComments))
                .size(theme::FONT_SMALL)
                .color(theme.text_dim),
        );
        return;
    }
    egui::ScrollArea::vertical().show(ui, |ui| {
        for comment in comments {
            let color = if comment.is_user {
                theme.cyan
            } else {
                theme.text_dim
            };
            ui.label(
                egui::RichText::new(format!("@{}", comment.author))
                    .size(theme::FONT_SMALL)
                    .color(color),
            );
            ui.label(
                egui::RichText::new(&comment.body)
                    .size(theme::FONT_SMALL)
                    .color(theme.text),
            );
            ui.add_space(8.0);
        }
    });
}

fn collection_top(ui: &mut Ui, theme: &Theme, shell: &mut Shell, lang: Lang, is_sound: bool) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::TAB_BAR_HEIGHT),
        Sense::hover(),
    );

    let back_rect =
        Rect::from_center_size(pos2(rect.min.x + 22.0, rect.center().y), vec2(28.0, 28.0));
    if widgets::back_button(ui, back_rect, theme).clicked() {
        shell.screen = Screen::Feed;
    }

    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        tr(lang, if is_sound { Text::Sound } else { Text::Hashtag }),
        theme::Theme::bold(theme::FONT_TAB),
        theme.text,
    );
}

fn inbox_top(ui: &mut Ui, theme: &Theme, shell: &mut Shell, lang: Lang) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::TAB_BAR_HEIGHT),
        Sense::hover(),
    );

    let back_rect =
        Rect::from_center_size(pos2(rect.min.x + 22.0, rect.center().y), vec2(28.0, 28.0));
    if widgets::back_button(ui, back_rect, theme).clicked() {
        shell.screen = Screen::Feed;
    }

    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        tr(lang, Text::Inbox),
        theme::Theme::bold(theme::FONT_TAB),
        theme.text,
    );
}

fn search_top(ui: &mut Ui, theme: &Theme, shell: &mut Shell, lang: Lang) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::TAB_BAR_HEIGHT),
        Sense::hover(),
    );

    let back_rect =
        Rect::from_center_size(pos2(rect.min.x + 22.0, rect.center().y), vec2(28.0, 28.0));
    if widgets::back_button(ui, back_rect, theme).clicked() {
        shell.screen = Screen::Feed;
    }

    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        tr(lang, Text::Search),
        theme::Theme::bold(theme::FONT_TAB),
        theme.text,
    );
}

fn editor_top(ui: &mut Ui, theme: &Theme, shell: &mut Shell, lang: Lang) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::TAB_BAR_HEIGHT),
        Sense::hover(),
    );

    let back_rect =
        Rect::from_center_size(pos2(rect.min.x + 22.0, rect.center().y), vec2(28.0, 28.0));
    if widgets::back_button(ui, back_rect, theme).clicked() {
        shell.screen = Screen::Feed;
    }

    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        tr(lang, Text::Create),
        theme::Theme::bold(theme::FONT_TAB),
        theme.text,
    );
}

fn profile_top(ui: &mut Ui, theme: &Theme, shell: &mut Shell, lang: Lang) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::TAB_BAR_HEIGHT),
        Sense::hover(),
    );

    let back_rect =
        Rect::from_center_size(pos2(rect.min.x + 22.0, rect.center().y), vec2(28.0, 28.0));
    if widgets::back_button(ui, back_rect, theme).clicked() {
        shell.screen = Screen::Feed;
    }

    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        tr(lang, Text::Profile),
        theme::Theme::bold(theme::FONT_TAB),
        theme.text,
    );
}

fn settings_top(ui: &mut Ui, theme: &Theme, shell: &mut Shell, lang: Lang) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::TAB_BAR_HEIGHT),
        Sense::hover(),
    );

    let back_rect =
        Rect::from_center_size(pos2(rect.min.x + 22.0, rect.center().y), vec2(28.0, 28.0));
    if widgets::back_button(ui, back_rect, theme).clicked() {
        shell.screen = Screen::Feed;
    }

    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        tr(lang, Text::Settings),
        theme::Theme::bold(theme::FONT_TAB),
        theme.text,
    );
}

fn bottom_bar(ui: &mut Ui, theme: &Theme, shell: &mut Shell, lang: Lang) -> Option<Nav> {
    let mut clicked = None;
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
        let response = ui.interact(
            cell,
            egui::Id::unique(("westfolk_nav", index)),
            Sense::click(),
        );

        if *item == Nav::Create {
            create_button(ui, cell.center(), theme);
        } else {
            let color = if shell.nav == *item {
                theme.text
            } else {
                theme.text_dim
            };
            ui.painter().text(
                cell.center(),
                Align2::CENTER_CENTER,
                tr(lang, nav_text(*item)),
                theme::Theme::font(theme::FONT_NAV),
                color,
            );
        }

        if response.clicked() {
            shell.nav = *item;
            clicked = Some(*item);
        }
    }
    clicked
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
fn create_button(ui: &mut Ui, center: egui::Pos2, theme: &Theme) {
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
