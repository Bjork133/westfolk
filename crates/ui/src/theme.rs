//! Токены темы: цвета, радиусы, размеры шрифтов и базовые отступы.
//!
//! Все экраны берут значения только отсюда, чтобы «как TikTok» держалось
//! системно, а не на глаз в каждом виджете.

use std::sync::Arc;

use egui::{Color32, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Vec2};

/// Inter (OFL) — свободный геометрический гротеск с кириллицей, близкий по духу
/// к проприетарному шрифту TikTok. Встроен в бинарь, чтобы на Windows и Android
/// не зависеть от системных шрифтов.
const INTER_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/Inter-Medium.ttf");
const INTER_BOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-Bold.ttf");

/// Семейство для полужирных подписей (имена авторов, счётчики).
pub const FAMILY_MEDIUM: &str = "inter-medium";
/// Семейство для заголовков и активных элементов.
pub const FAMILY_BOLD: &str = "inter-bold";

/// Палитра и метрики одного вида. Пока один тёмный вид, как в приложении.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub bg: Color32,
    pub surface: Color32,
    pub surface_raised: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub red: Color32,
    pub cyan: Color32,
    pub border: Color32,
}

pub const DARK: Theme = Theme {
    bg: Color32::BLACK,
    surface: Color32::from_rgb(0x16, 0x18, 0x23),
    surface_raised: Color32::from_rgb(0x21, 0x23, 0x2d),
    text: Color32::WHITE,
    text_dim: Color32::from_rgb(0x8a, 0x8b, 0x91),
    red: Color32::from_rgb(0xfe, 0x2c, 0x55),
    cyan: Color32::from_rgb(0x25, 0xf4, 0xee),
    border: Color32::from_rgb(0x2f, 0x2f, 0x36),
};

pub const RADIUS_SM: u8 = 4;
pub const RADIUS_MD: u8 = 8;
pub const RADIUS_LG: u8 = 12;
pub const RADIUS_PILL: u8 = 255;

pub const FONT_TAB: f32 = 16.0;
pub const FONT_NAV: f32 = 11.0;
pub const FONT_BODY: f32 = 15.0;
pub const FONT_SMALL: f32 = 12.0;
pub const FONT_TITLE: f32 = 20.0;

pub const TAB_BAR_HEIGHT: f32 = 44.0;
pub const NAV_BAR_HEIGHT: f32 = 52.0;

/// Ширина «телефонной» колонки в мобильном макете.
pub const PHONE_WIDTH: f32 = 480.0;
/// Порог, после которого включается широкий (веб-) макет.
pub const DESKTOP_BREAKPOINT: f32 = 900.0;

impl Theme {
    /// Ставит встроенные шрифты и палитру в контекст egui.
    ///
    /// Вызывается один раз при создании окна.
    pub fn apply(self, ctx: &egui::Context) {
        install_fonts(ctx);

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = self.bg;
        visuals.window_fill = self.bg;
        visuals.extreme_bg_color = self.bg;
        visuals.faint_bg_color = self.surface;
        visuals.override_text_color = Some(self.text);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.inactive.bg_fill = self.surface;
        visuals.selection.bg_fill = self.red;
        ctx.set_visuals(visuals);

        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = Vec2::new(8.0, 8.0);
            style.spacing.button_padding = Vec2::new(10.0, 6.0);
            style
                .text_styles
                .insert(TextStyle::Body, FontId::proportional(FONT_BODY));
            style
                .text_styles
                .insert(TextStyle::Button, FontId::proportional(FONT_BODY));
            style
                .text_styles
                .insert(TextStyle::Small, FontId::proportional(FONT_SMALL));
            style
                .text_styles
                .insert(TextStyle::Heading, FontId::proportional(FONT_TITLE));
        });
    }

    pub fn font(size: f32) -> FontId {
        FontId::proportional(size)
    }

    /// Полужирное начертание из встроенного Inter.
    pub fn bold(size: f32) -> FontId {
        FontId::new(size, FontFamily::Name(FAMILY_BOLD.into()))
    }
}

/// Регистрирует Inter как основной шрифт и два начертания сверху.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        ("inter-regular", INTER_REGULAR),
        ("inter-medium", INTER_MEDIUM),
        ("inter-bold", INTER_BOLD),
    ] {
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(egui::FontData::from_static(bytes)),
        );
    }
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter-regular".to_owned());
    fonts.families.insert(
        FontFamily::Name(FAMILY_MEDIUM.into()),
        vec!["inter-medium".to_owned(), "inter-regular".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name(FAMILY_BOLD.into()),
        vec!["inter-bold".to_owned(), "inter-regular".to_owned()],
    );
    ctx.set_fonts(fonts);
}
