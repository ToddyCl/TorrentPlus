use std::sync::Arc;

use eframe::egui::{
    self, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Stroke,
    TextStyle, TextureHandle, TextureOptions, Vec2, Visuals,
};
use image::imageops::FilterType;

const PALMS_BG_BYTES: &[u8] = include_bytes!("../../resources/palms-bg.jpg");
const APP_LOGO_BYTES: &[u8] = include_bytes!("../../resources/icon.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

impl Theme {
    pub fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub fn from_str(value: &str) -> Self {
        if value == "light" {
            Self::Light
        } else {
            Self::Dark
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn text(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(245, 243, 255),
            Self::Light => Color32::from_rgb(31, 27, 51),
        }
    }

    pub fn secondary(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(214, 206, 232),
            Self::Light => Color32::from_rgb(67, 60, 94),
        }
    }

    pub fn muted(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(172, 162, 204),
            Self::Light => Color32::from_rgb(90, 82, 122),
        }
    }

    pub fn nav_active(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(81, 64, 184),
            Self::Light => Color32::from_rgb(76, 66, 168),
        }
    }

    pub fn accent(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(157, 141, 247),
            Self::Light => Color32::from_rgb(87, 81, 156),
        }
    }

    pub fn btn_green(self) -> Color32 {
        Color32::from_rgb(21, 128, 61)
    }

    pub fn btn_green_hover(self) -> Color32 {
        Color32::from_rgb(22, 101, 52)
    }

    pub fn green_ink(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(74, 222, 128),
            Self::Light => Color32::from_rgb(22, 101, 52),
        }
    }

    pub fn green_live(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(34, 197, 94),
            Self::Light => Color32::from_rgb(21, 122, 60),
        }
    }

    pub fn coral(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(244, 151, 142),
            Self::Light => Color32::from_rgb(196, 69, 83),
        }
    }

    pub fn coral_border(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(244, 151, 142, 110),
            Self::Light => Color32::from_rgba_unmultiplied(87, 81, 156, 100),
        }
    }

    pub fn amber_ink(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(251, 191, 36),
            Self::Light => Color32::from_rgb(180, 83, 9),
        }
    }

    pub fn folder_gold(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(249, 195, 122),
            Self::Light => Color32::from_rgb(180, 83, 9),
        }
    }

    pub fn error_red(self) -> Color32 {
        Color32::from_rgb(224, 82, 99)
    }

    pub fn pane(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(13, 15, 28, 204),
            Self::Light => Color32::from_rgba_unmultiplied(255, 252, 255, 224),
        }
    }

    pub fn pane_subtle(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(22, 25, 44, 184),
            Self::Light => Color32::from_rgba_unmultiplied(245, 239, 252, 186),
        }
    }

    pub fn panel_solid(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(20, 18, 38, 246),
            Self::Light => Color32::from_rgba_unmultiplied(255, 252, 255, 246),
        }
    }

    pub fn pill_bg(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(255, 255, 255, 20),
            Self::Light => Color32::from_rgba_unmultiplied(87, 81, 156, 30),
        }
    }

    pub fn btn_bg(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(37, 32, 66, 214),
            Self::Light => Color32::from_rgba_unmultiplied(255, 255, 255, 220),
        }
    }

    pub fn btn_hover(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(52, 45, 90, 236),
            Self::Light => Color32::from_rgba_unmultiplied(240, 233, 250, 242),
        }
    }

    pub fn input_bg(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(15, 13, 29, 214),
            Self::Light => Color32::from_rgba_unmultiplied(242, 236, 250, 240),
        }
    }

    pub fn row_hover(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(167, 139, 250, 38),
            Self::Light => Color32::from_rgba_unmultiplied(114, 92, 174, 30),
        }
    }

    pub fn row_selected(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(124, 98, 218, 82),
            Self::Light => Color32::from_rgba_unmultiplied(102, 86, 174, 56),
        }
    }

    pub fn border(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(255, 255, 255, 28),
            Self::Light => Color32::from_rgba_unmultiplied(94, 78, 142, 76),
        }
    }

    pub fn border_subtle(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(180, 158, 240, 28),
            Self::Light => Color32::from_rgba_unmultiplied(94, 78, 142, 34),
        }
    }

    pub fn veil(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(10, 12, 24, 92),
            Self::Light => Color32::from_rgba_unmultiplied(252, 247, 255, 58),
        }
    }

    pub fn bar_bg(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgba_unmultiplied(20, 18, 38, 224),
            Self::Light => Color32::from_rgba_unmultiplied(218, 210, 236, 234),
        }
    }

    pub fn bar_downloading(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(124, 107, 240),
            Self::Light => Color32::from_rgb(118, 105, 224),
        }
    }

    pub fn bar_seeding(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(30, 168, 92),
            Self::Light => Color32::from_rgb(34, 160, 90),
        }
    }
}

pub struct BackdropTextures {
    pub crisp: Option<TextureHandle>,
    pub blurred: Option<TextureHandle>,
    pub logo: Option<TextureHandle>,
}

impl BackdropTextures {
    pub fn load(ctx: &Context) -> Self {
        let mut crisp = None;
        let mut blurred = None;

        if let Ok(img) = image::load_from_memory(PALMS_BG_BYTES) {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            crisp = Some(ctx.load_texture(
                "palms-crisp",
                egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()),
                TextureOptions::LINEAR,
            ));

            // Downsample + fast Gaussian-style blur once at startup for zero-cost frosted glass
            let small = img.resize(480, 300, FilterType::Triangle);
            let blur_rgba = image::imageops::blur(&small.to_rgba8(), 6.5);
            let b_size = [blur_rgba.width() as usize, blur_rgba.height() as usize];
            blurred = Some(ctx.load_texture(
                "palms-blur",
                egui::ColorImage::from_rgba_unmultiplied(b_size, blur_rgba.as_raw()),
                TextureOptions::LINEAR,
            ));
        }

        let logo = image::load_from_memory(APP_LOGO_BYTES).ok().map(|img| {
            let rgba = img.resize(96, 96, FilterType::Lanczos3).to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            ctx.load_texture(
                "app-logo",
                egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()),
                TextureOptions::LINEAR,
            )
        });

        Self {
            crisp,
            blurred,
            logo,
        }
    }
}

pub fn cover_uv(image_size: Vec2, viewport: Rect) -> Rect {
    let image_aspect = image_size.x / image_size.y.max(1.0);
    let rect_aspect = viewport.width() / viewport.height().max(1.0);
    let mut uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    if image_aspect > rect_aspect {
        let visible = rect_aspect / image_aspect;
        uv.min.x = (1.0 - visible) * 0.5;
        uv.max.x = 1.0 - uv.min.x;
    } else {
        let visible = image_aspect / rect_aspect;
        uv.min.y = (1.0 - visible) * 0.5;
        uv.max.y = 1.0 - uv.min.y;
    }
    uv
}

pub fn sub_uv(viewport: Rect, base_uv: Rect, target: Rect) -> Rect {
    let vw = viewport.width().max(1.0);
    let vh = viewport.height().max(1.0);
    let u0 = base_uv.min.x + ((target.min.x - viewport.min.x) / vw) * base_uv.width();
    let u1 = base_uv.min.x + ((target.max.x - viewport.min.x) / vw) * base_uv.width();
    let v0 = base_uv.min.y + ((target.min.y - viewport.min.y) / vh) * base_uv.height();
    let v1 = base_uv.min.y + ((target.max.y - viewport.min.y) / vh) * base_uv.height();
    Rect::from_min_max(
        Pos2::new(u0.clamp(0.0, 1.0), v0.clamp(0.0, 1.0)),
        Pos2::new(u1.clamp(0.0, 1.0), v1.clamp(0.0, 1.0)),
    )
}

pub fn paint_root_background(
    painter: &egui::Painter,
    viewport: Rect,
    textures: &BackdropTextures,
    theme: Theme,
) {
    if let Some(tex) = &textures.crisp {
        let uv = cover_uv(tex.resolution_vec2(), viewport);
        painter.image(tex.id(), viewport, uv, Color32::WHITE);
        painter.rect_filled(viewport, 0.0, theme.veil());
    } else {
        painter.rect_filled(viewport, 0.0, Color32::from_rgb(13, 11, 24));
    }
}

pub fn apply_theme(ctx: &Context, theme: Theme) {
    load_system_fonts(ctx);
    let mut visuals = match theme {
        Theme::Dark => Visuals::dark(),
        Theme::Light => Visuals::light(),
    };
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = theme.panel_solid();
    visuals.extreme_bg_color = theme.input_bg();
    visuals.faint_bg_color = theme.pane_subtle();
    visuals.override_text_color = Some(theme.text());
    visuals.weak_text_color = Some(theme.muted());
    visuals.selection.bg_fill = theme.row_selected();
    visuals.selection.stroke = Stroke::new(1.0, theme.accent());

    visuals.widgets.noninteractive.bg_fill = theme.pane_subtle();
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, theme.border());
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, theme.text());
    visuals.widgets.noninteractive.corner_radius = 10.into();

    visuals.widgets.inactive.bg_fill = theme.btn_bg();
    visuals.widgets.inactive.weak_bg_fill = theme.btn_bg();
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, theme.border());
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, theme.text());
    visuals.widgets.inactive.corner_radius = 8.into();

    visuals.widgets.hovered.bg_fill = theme.btn_hover();
    visuals.widgets.hovered.weak_bg_fill = theme.btn_hover();
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, theme.accent());
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, theme.text());
    visuals.widgets.hovered.corner_radius = 8.into();

    visuals.widgets.active.bg_fill = theme.nav_active();
    visuals.widgets.active.weak_bg_fill = theme.nav_active();
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, theme.accent());
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.corner_radius = 8.into();

    visuals.widgets.open.bg_fill = theme.btn_hover();
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, theme.accent());
    visuals.widgets.open.corner_radius = 8.into();

    visuals.window_corner_radius = 16.into();
    visuals.menu_corner_radius = 12.into();
    visuals.window_stroke = Stroke::new(1.0, theme.border());
    ctx.set_visuals(visuals);

    ctx.global_style_mut(|style| {
        style.text_styles = [
            (
                TextStyle::Small,
                FontId::new(11.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(12.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Heading,
                FontId::new(17.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(11.5, FontFamily::Monospace),
            ),
        ]
        .into();
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.scroll = egui::style::ScrollStyle {
            bar_width: 7.0,
            handle_min_length: 24.0,
            ..Default::default()
        };
    });
}

fn load_system_fonts(ctx: &Context) {
    if ctx.memory(|memory| {
        memory
            .data
            .get_temp::<bool>(egui::Id::unique("torrent-fonts-loaded"))
            .unwrap_or(false)
    }) {
        return;
    }
    let mut definitions = FontDefinitions::default();
    let fonts = [
        (
            "segoe",
            "C:\\Windows\\Fonts\\segoeui.ttf",
            FontFamily::Proportional,
        ),
        (
            "segoe-semi",
            "C:\\Windows\\Fonts\\seguisb.ttf",
            FontFamily::Proportional,
        ),
        (
            "consolas",
            "C:\\Windows\\Fonts\\consola.ttf",
            FontFamily::Monospace,
        ),
    ];
    for (name, path, family) in fonts {
        if let Ok(bytes) = std::fs::read(path) {
            definitions
                .font_data
                .insert(name.to_string(), Arc::new(FontData::from_owned(bytes)));
            if let Some(family_fonts) = definitions.families.get_mut(&family) {
                if name == "segoe-semi" {
                    family_fonts.push(name.to_string());
                } else {
                    family_fonts.insert(0, name.to_string());
                }
            }
        }
    }
    ctx.set_fonts(definitions);
    ctx.memory_mut(|memory| {
        memory
            .data
            .insert_temp(egui::Id::unique("torrent-fonts-loaded"), true)
    });
}
