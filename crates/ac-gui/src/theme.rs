//! Colors, spacing, radii, type scale and the global egui style.
//! Components use these tokens only; no hex values live outside this file.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals};

// Surfaces
pub const BG: Color32 = Color32::from_rgb(14, 12, 18);
pub const SURFACE: Color32 = Color32::from_rgb(23, 20, 29);
pub const SURFACE_RAISED: Color32 = Color32::from_rgb(31, 27, 39);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(41, 35, 53);
pub const BORDER: Color32 = Color32::from_rgb(48, 41, 60);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(72, 62, 88);

// Text
pub const TEXT: Color32 = Color32::from_rgb(245, 240, 247);
pub const TEXT_DIM: Color32 = Color32::from_rgb(157, 147, 170);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(107, 98, 120);

// Accent (pink / magenta)
pub const ACCENT: Color32 = Color32::from_rgb(255, 46, 147);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(255, 90, 168);
pub const ACCENT_DEEP: Color32 = Color32::from_rgb(176, 24, 95);
pub const ACCENT_SUBTLE: Color32 = Color32::from_rgb(58, 21, 48);

// Status
pub const SUCCESS: Color32 = Color32::from_rgb(61, 220, 151);
pub const DANGER: Color32 = Color32::from_rgb(255, 91, 110);
pub const WARN: Color32 = Color32::from_rgb(255, 181, 71);

// Spacing scale (px)
pub const XS: f32 = 4.0;
pub const SM: f32 = 8.0;
pub const MD: f32 = 12.0;
pub const LG: f32 = 16.0;
pub const XL: f32 = 24.0;

// Radii (px)
pub const RADIUS_SM: u8 = 8;
pub const RADIUS_MD: u8 = 12;
pub const RADIUS_PILL: u8 = 255;

// Type scale
pub const TEXT_BODY: f32 = 15.0;
pub const TEXT_SMALL: f32 = 13.0;
pub const TEXT_HEADING: f32 = 24.0;

/// Animation durations (seconds).
pub const ANIM_FAST: f32 = 0.12;
pub const ANIM_MEDIUM: f32 = 0.22;

/// Pixels a hovered card or button lifts by.
pub const LIFT: f32 = 2.0;

pub fn radius_sm() -> CornerRadius {
    CornerRadius::same(RADIUS_SM)
}

pub fn radius_md() -> CornerRadius {
    CornerRadius::same(RADIUS_MD)
}

pub fn border_stroke() -> Stroke {
    Stroke::new(1.0, BORDER)
}

/// Applies the custom dark visuals, type scale and spacing to the context.
pub fn apply(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, FontId::new(TEXT_HEADING, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(TEXT_BODY, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(TEXT_BODY, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(TEXT_SMALL, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(TEXT_SMALL, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(SM, SM);
        style.spacing.button_padding = egui::vec2(LG, SM + 2.0);
        style.spacing.interact_size.y = 32.0;
        style.spacing.scroll.bar_width = 8.0;
        style.animation_time = ANIM_MEDIUM;
        style.visuals = visuals();
    });
}

fn visuals() -> Visuals {
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SURFACE;
    v.window_stroke = border_stroke();
    v.window_corner_radius = radius_md();
    v.extreme_bg_color = SURFACE;
    v.faint_bg_color = SURFACE;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = ACCENT_HOVER;
    v.selection.bg_fill = ACCENT_SUBTLE;
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.text_cursor.stroke = Stroke::new(2.0, ACCENT);

    let rounding = radius_sm();
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = rounding;
    }
    v.widgets.noninteractive.bg_fill = SURFACE;
    v.widgets.noninteractive.weak_bg_fill = SURFACE;
    v.widgets.noninteractive.bg_stroke = border_stroke();
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
    v.widgets.inactive.bg_fill = SURFACE_RAISED;
    v.widgets.inactive.weak_bg_fill = SURFACE_RAISED;
    v.widgets.inactive.bg_stroke = border_stroke();
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.hovered.bg_fill = SURFACE_HOVER;
    v.widgets.hovered.weak_bg_fill = SURFACE_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.active.bg_fill = ACCENT_DEEP;
    v.widgets.active.weak_bg_fill = ACCENT_DEEP;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    v
}

/// Linear blend of two colors, `t` in 0..=1.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

/// Same color with alpha multiplied by `a` (0..=1).
pub fn with_alpha(c: Color32, a: f32) -> Color32 {
    let alpha = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Standard card frame: raised surface, subtle stroke, medium radius.
pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(border_stroke())
        .corner_radius(radius_md())
        .inner_margin(LG)
}

/// Panel frame: background with uniform outer padding.
pub fn panel_frame() -> egui::Frame {
    egui::Frame::new().fill(BG).inner_margin(LG)
}
