//! Лента: вертикальный кадр генератора, правый рейл, подпись, прогресс и
//! шторка комментариев.
//!
//! Свайп и смена элемента живут в приложении: экран рисует то, что ему
//! передали, и возвращает действия пользователя.

use egui::{
    Align2, Color32, CornerRadius, Rect, RichText, Sense, Shape, Stroke, TextEdit, Ui, UiBuilder,
    pos2, vec2,
};

use crate::i18n::{Lang, Text, theme_text, tr};
use crate::icons::{IconKind, Icons};
use crate::screens::{
    CommentsOutcome, CommentsSheet, FeedAction, FeedFrame, FeedResponse, ShareOutcome, ShareSheet,
};
use crate::theme::{self, Theme};

pub fn show(
    ui: &mut Ui,
    theme: &Theme,
    lang: Lang,
    frame: Option<FeedFrame>,
    sheet: Option<&mut CommentsSheet>,
    share: Option<&mut ShareSheet>,
    icons: Option<&Icons>,
) -> FeedResponse {
    let mut response = FeedResponse::default();
    let available = ui.available_rect_before_wrap();
    let Some(frame) = frame else {
        placeholder(ui, theme, lang);
        return response;
    };

    // Вертикаль 9:16, вписанная в доступное место.
    let mut height = available.height();
    let mut width = height * 9.0 / 16.0;
    if available.width() >= theme::DESKTOP_BREAKPOINT && width > theme::PHONE_WIDTH {
        width = theme::PHONE_WIDTH;
        height = width * 16.0 / 9.0;
    }
    if width > available.width() {
        width = available.width();
        height = width * 16.0 / 9.0;
    }

    let rect = Rect::from_center_size(available.center(), vec2(width, height));
    ui.interact(rect, egui::Id::unique("westfolk_feed_item"), Sense::hover());

    ui.painter().image(
        frame.texture,
        rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );

    response.action = rail(ui, theme, &frame, rect, icons);
    caption(ui, theme, lang, &frame, rect);
    progress(ui, &frame, rect);

    if let Some(sheet) = sheet {
        response.comments = comments_sheet(ui, theme, lang, &frame, rect, sheet);
    }
    if let Some(share) = share {
        response.share = share_sheet(ui, theme, lang, rect, share);
    }

    response
}

fn share_sheet(
    ui: &mut Ui,
    theme: &Theme,
    lang: Lang,
    rect: Rect,
    share: &mut ShareSheet,
) -> ShareOutcome {
    let top = rect.min.y + rect.height() * 0.55;
    let sheet_rect = Rect::from_min_max(pos2(rect.min.x, top), rect.max);
    ui.painter().rect_filled(
        sheet_rect,
        CornerRadius {
            nw: 14,
            ne: 14,
            sw: 0,
            se: 0,
        },
        theme.surface,
    );

    let mut outcome = ShareOutcome::None;
    let inner = sheet_rect.shrink2(vec2(14.0, 10.0));
    let mut sheet_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );

    sheet_ui.horizontal(|ui| {
        ui.label(
            RichText::new(tr(lang, Text::Sharing))
                .size(theme::FONT_BODY)
                .color(theme.text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let close = ui.add(
                egui::Label::new(
                    RichText::new("×")
                        .size(theme::FONT_TITLE)
                        .color(theme.text_dim),
                )
                .sense(Sense::click()),
            );
            if close.clicked() {
                outcome = ShareOutcome::Close;
            }
        });
    });

    sheet_ui.add_space(8.0);
    sheet_ui.horizontal(|ui| {
        let download = egui::Button::new(
            RichText::new(tr(lang, Text::Download))
                .size(theme::FONT_SMALL)
                .color(theme.bg),
        )
        .fill(theme.text)
        .corner_radius(theme::RADIUS_PILL)
        .min_size(vec2(130.0, 32.0));
        if ui.add(download).clicked() {
            outcome = ShareOutcome::Download;
        }

        let copy = egui::Button::new(
            RichText::new(tr(lang, Text::CopyLink))
                .size(theme::FONT_SMALL)
                .color(theme.text),
        )
        .fill(theme.surface_raised)
        .corner_radius(theme::RADIUS_PILL)
        .min_size(vec2(130.0, 32.0));
        if ui.add(copy).clicked() {
            outcome = ShareOutcome::CopyLink;
        }
    });

    if let Some(status) = &share.status {
        sheet_ui.add_space(8.0);
        sheet_ui.label(
            RichText::new(status)
                .size(theme::FONT_SMALL)
                .color(theme.cyan),
        );
    }

    outcome
}

fn rail(
    ui: &mut Ui,
    theme: &Theme,
    frame: &FeedFrame,
    rect: Rect,
    icons: Option<&Icons>,
) -> Option<FeedAction> {
    let x = rect.max.x - 26.0;
    let step = 58.0;
    let bottom = rect.max.y - 118.0;
    let mut action = None;

    let items = [
        (
            bottom - step * 4.0,
            Icon::Heart,
            frame.likes,
            "westfolk_rail_like",
            FeedAction::Like,
            frame.liked,
        ),
        (
            bottom - step * 3.0,
            Icon::Comment,
            frame.comments,
            "westfolk_rail_comment",
            FeedAction::Comment,
            false,
        ),
        (
            bottom - step * 2.0,
            Icon::Bookmark,
            0,
            "westfolk_rail_save",
            FeedAction::Save,
            frame.saved,
        ),
        (
            bottom - step,
            Icon::Share,
            0,
            "westfolk_rail_share",
            FeedAction::Share,
            false,
        ),
    ];

    for (y, icon, count, id, item_action, active) in items {
        let center = pos2(x, y);
        let hit = ui.interact(
            Rect::from_center_size(center, vec2(44.0, 44.0)),
            egui::Id::unique(id),
            Sense::click(),
        );
        let color = if active {
            theme.red
        } else if hit.hovered() {
            theme.text
        } else {
            Color32::WHITE
        };
        let texture = icons.and_then(|icons| {
            icon_kind(icon).and_then(|kind| icons.texture(kind).map(|texture| texture.id()))
        });
        if let Some(texture) = texture {
            ui.painter().image(
                texture,
                Rect::from_center_size(center, vec2(28.0, 28.0)),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                color,
            );
        } else {
            draw_icon(ui, icon, center, 28.0, color);
        }
        if count > 0 {
            ui.painter().text(
                pos2(center.x, center.y + 20.0),
                Align2::CENTER_TOP,
                short_count(count),
                theme::Theme::font(theme::FONT_SMALL),
                color,
            );
        }
        if hit.clicked() {
            action = Some(item_action);
        }
    }

    // Аватарка автора: плюс подписки, пока подписки нет.
    let avatar_center = pos2(x, bottom - step * 5.0 - 12.0);
    let avatar = Color32::from_rgb(frame.avatar[0], frame.avatar[1], frame.avatar[2]);
    let avatar_hit = ui.interact(
        Rect::from_center_size(avatar_center, vec2(44.0, 44.0)),
        egui::Id::unique("westfolk_rail_author"),
        Sense::click(),
    );
    ui.painter().circle_filled(avatar_center, 22.0, avatar);
    ui.painter().circle_stroke(
        avatar_center,
        22.0,
        Stroke::new(1.5, Color32::from_white_alpha(160)),
    );

    if avatar_hit.clicked() {
        action = Some(FeedAction::OpenAuthor);
    }
    if !frame.following {
        let badge = pos2(avatar_center.x, avatar_center.y + 20.0);
        let badge_hit = ui.interact(
            Rect::from_center_size(badge, vec2(20.0, 20.0)),
            egui::Id::unique("westfolk_rail_follow"),
            Sense::click(),
        );
        ui.painter().circle_filled(badge, 9.0, theme.red);
        let plus = Stroke::new(1.8, Color32::WHITE);
        ui.painter().line_segment(
            [pos2(badge.x - 4.0, badge.y), pos2(badge.x + 4.0, badge.y)],
            plus,
        );
        ui.painter().line_segment(
            [pos2(badge.x, badge.y - 4.0), pos2(badge.x, badge.y + 4.0)],
            plus,
        );
        if badge_hit.clicked() {
            action = Some(FeedAction::Follow);
        }
    }

    // Диск звука: вращается вместе с проигрыванием, тап открывает страницу.
    let disc_center = pos2(x, bottom);
    let disc_hit = ui.interact(
        Rect::from_center_size(disc_center, vec2(44.0, 44.0)),
        egui::Id::unique("westfolk_rail_sound"),
        Sense::click(),
    );
    ui.painter()
        .circle_filled(disc_center, 21.0, theme.surface_raised);
    ui.painter().circle_stroke(
        disc_center,
        21.0,
        Stroke::new(1.0, Color32::from_white_alpha(120)),
    );
    for index in 0..3 {
        let angle = frame.disc_angle + index as f32 * std::f32::consts::TAU / 3.0;
        ui.painter().circle_filled(
            pos2(
                disc_center.x + angle.cos() * 13.0,
                disc_center.y + angle.sin() * 13.0,
            ),
            2.4,
            Color32::from_white_alpha(170),
        );
    }
    ui.painter()
        .circle_filled(disc_center, 6.0, Color32::from_white_alpha(210));
    if disc_hit.clicked() {
        action = Some(FeedAction::OpenSound);
    }

    action
}

fn caption(ui: &mut Ui, theme: &Theme, lang: Lang, frame: &FeedFrame, rect: Rect) {
    let left = rect.min.x + 14.0;
    let max_width = (rect.width() - 80.0).max(120.0);
    let mut y = rect.max.y - 16.0;

    let sound_line = format!("{} · {}", tr(lang, Text::Sound), frame.sound_name);
    let sound_galley = ui.painter().layout(
        sound_line,
        theme::Theme::font(theme::FONT_SMALL),
        theme.text_dim,
        max_width,
    );
    y -= sound_galley.size().y;
    ui.painter()
        .galley(pos2(left, y), sound_galley.clone(), theme.text_dim);

    let author_line = format!(
        "@{}  ·  {} · {} c",
        frame.author,
        tr(lang, theme_text(frame.theme)),
        frame.duration_ms / 1000
    );
    let author_galley = ui.painter().layout(
        author_line,
        theme::Theme::bold(theme::FONT_SMALL),
        theme.text,
        max_width,
    );
    y -= author_galley.size().y + 4.0;
    ui.painter()
        .galley(pos2(left, y), author_galley.clone(), theme.text);

    let caption_galley = ui.painter().layout(
        frame.caption.clone(),
        theme::Theme::font(theme::FONT_SMALL),
        Color32::from_white_alpha(230),
        max_width,
    );
    y -= caption_galley.size().y + 6.0;
    ui.painter()
        .galley(pos2(left, y), caption_galley, Color32::WHITE);
}

fn progress(ui: &mut Ui, frame: &FeedFrame, rect: Rect) {
    let track = Rect::from_min_size(pos2(rect.min.x, rect.max.y - 3.0), vec2(rect.width(), 2.0));
    ui.painter()
        .rect_filled(track, CornerRadius::ZERO, Color32::from_white_alpha(40));
    let filled = Rect::from_min_size(
        track.min,
        vec2(
            track.width() * frame.progress.clamp(0.0, 1.0),
            track.height(),
        ),
    );
    ui.painter()
        .rect_filled(filled, CornerRadius::ZERO, Color32::from_white_alpha(220));
}

fn comments_sheet(
    ui: &mut Ui,
    theme: &Theme,
    lang: Lang,
    frame: &FeedFrame,
    rect: Rect,
    sheet: &mut CommentsSheet,
) -> CommentsOutcome {
    let top = rect.min.y + rect.height() * 0.38;
    let sheet_rect = Rect::from_min_max(pos2(rect.min.x, top), rect.max);
    ui.painter().rect_filled(
        sheet_rect,
        CornerRadius {
            nw: 14,
            ne: 14,
            sw: 0,
            se: 0,
        },
        theme.surface,
    );

    let mut outcome = CommentsOutcome::None;
    let inner = sheet_rect.shrink2(vec2(14.0, 10.0));
    let mut sheet_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );

    sheet_ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "{} ({})",
                tr(lang, Text::Comments),
                sheet.count.max(frame.comments)
            ))
            .size(theme::FONT_BODY)
            .color(theme.text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let close = ui.add(
                egui::Label::new(
                    RichText::new("×")
                        .size(theme::FONT_TITLE)
                        .color(theme.text_dim),
                )
                .sense(Sense::click()),
            );
            if close.clicked() {
                outcome = CommentsOutcome::Close;
            }
        });
    });

    sheet_ui.add_space(6.0);

    let input_height = 34.0;
    let list_height = (sheet_ui.available_height() - input_height - 10.0).max(60.0);
    egui::ScrollArea::vertical()
        .max_height(list_height)
        .show(&mut sheet_ui, |ui| {
            if sheet.rows.is_empty() {
                ui.label(
                    RichText::new(tr(lang, Text::NoComments))
                        .size(theme::FONT_SMALL)
                        .color(theme.text_dim),
                );
            }
            for row in &sheet.rows {
                let name_color = if row.is_user {
                    theme.cyan
                } else {
                    theme.text_dim
                };
                ui.label(
                    RichText::new(format!("@{}", row.author))
                        .size(theme::FONT_SMALL)
                        .color(name_color),
                );
                ui.label(
                    RichText::new(&row.body)
                        .size(theme::FONT_BODY)
                        .color(theme.text),
                );
                ui.add_space(6.0);
            }
        });

    sheet_ui.add_space(4.0);
    sheet_ui.horizontal(|ui| {
        let edit = ui.add(
            TextEdit::singleline(&mut sheet.draft)
                .hint_text(tr(lang, Text::CommentHint))
                .desired_width(ui.available_width() - 96.0),
        );
        let send = ui.add(
            egui::Button::new(
                RichText::new(tr(lang, Text::Send))
                    .size(theme::FONT_SMALL)
                    .color(theme.bg),
            )
            .fill(theme.text)
            .corner_radius(theme::RADIUS_PILL),
        );
        let submitted = send.clicked()
            || (edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)));
        if submitted && !sheet.draft.trim().is_empty() {
            outcome = CommentsOutcome::Send;
        }
    });

    outcome
}

fn short_count(value: i64) -> String {
    match value {
        0..=999 => value.to_string(),
        1_000..=999_999 => format!("{:.1}K", value as f64 / 1_000.0),
        _ => format!("{:.1}M", value as f64 / 1_000_000.0),
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Heart,
    Comment,
    Bookmark,
    Share,
}

fn icon_kind(icon: Icon) -> Option<IconKind> {
    match icon {
        Icon::Heart => Some(IconKind::Heart),
        Icon::Comment => Some(IconKind::Comment),
        Icon::Share => Some(IconKind::Share),
        Icon::Bookmark => None,
    }
}

fn draw_icon(ui: &mut Ui, icon: Icon, center: egui::Pos2, size: f32, color: Color32) {
    let painter = ui.painter();
    match icon {
        Icon::Heart => {
            let radius = size * 0.26;
            painter.circle_filled(
                pos2(center.x - radius * 0.9, center.y - radius * 0.35),
                radius,
                color,
            );
            painter.circle_filled(
                pos2(center.x + radius * 0.9, center.y - radius * 0.35),
                radius,
                color,
            );
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(center.x - radius * 1.78, center.y - radius * 0.15),
                    pos2(center.x + radius * 1.78, center.y - radius * 0.15),
                    pos2(center.x, center.y + radius * 1.7),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Comment => {
            let body = Rect::from_center_size(
                pos2(center.x, center.y - 2.0),
                vec2(size * 0.95, size * 0.75),
            );
            painter.rect_filled(body, CornerRadius::same(9), color);
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(center.x - 5.0, body.max.y - 1.0),
                    pos2(center.x + 4.0, body.max.y - 1.0),
                    pos2(center.x - 7.0, body.max.y + 7.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Bookmark => {
            let width = size * 0.62;
            let height = size * 0.82;
            let left = center.x - width / 2.0;
            let right = center.x + width / 2.0;
            let top = center.y - height / 2.0;
            let bottom = center.y + height / 2.0;
            let notch = bottom - height * 0.28;
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(left, top),
                    pos2(right, top),
                    pos2(right, bottom),
                    pos2(center.x, notch),
                    pos2(left, bottom),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Share => {
            let stroke = Stroke::new(2.4, color);
            let tail = pos2(center.x - 11.0, center.y + 9.0);
            let head = pos2(center.x + 10.0, center.y - 9.0);
            painter.line_segment([tail, head], stroke);
            painter.line_segment([head, pos2(head.x - 8.0, head.y + 1.0)], stroke);
            painter.line_segment([head, pos2(head.x - 1.0, head.y + 8.0)], stroke);
        }
    }
}

fn placeholder(ui: &mut Ui, theme: &Theme, lang: Lang) {
    ui.add_space(64.0);
    ui.vertical_centered(|ui| {
        ui.label(
            egui::RichText::new(tr(lang, Text::FeedPlaceholder))
                .size(theme::FONT_TITLE)
                .color(theme.text),
        );
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(tr(lang, Text::FeedHint))
                .size(theme::FONT_BODY)
                .color(theme.text_dim),
        );
    });
}
