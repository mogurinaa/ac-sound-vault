//! Buttons with hover glow, lift and an optional pulsing glow for the primary action.

use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Sense, Stroke};

use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Ghost,
}

pub struct AccentButton<'a> {
    label: &'a str,
    kind: Kind,
    enabled: bool,
    big: bool,
    /// Extra glow strength in 0..=1, used for the pulsing primary action.
    glow: f32,
}

impl<'a> AccentButton<'a> {
    pub fn primary(label: &'a str) -> Self {
        Self::new(label, Kind::Primary)
    }

    pub fn ghost(label: &'a str) -> Self {
        Self::new(label, Kind::Ghost)
    }

    fn new(label: &'a str, kind: Kind) -> Self {
        Self {
            label,
            kind,
            enabled: true,
            big: false,
            glow: 0.0,
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn big(mut self) -> Self {
        self.big = true;
        self
    }

    pub fn glow(mut self, glow: f32) -> Self {
        self.glow = glow;
        self
    }

    pub fn show(self, ui: &mut egui::Ui) -> egui::Response {
        let font_size = if self.big { 17.0 } else { theme::TEXT_BODY };
        let font = FontId::proportional(font_size);
        let pad = if self.big {
            egui::vec2(32.0, 14.0)
        } else {
            egui::vec2(18.0, 8.0)
        };
        let text_size = ui
            .painter()
            .layout_no_wrap(self.label.to_string(), font.clone(), Color32::WHITE)
            .size();
        let size = text_size + pad * 2.0;

        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let hovered = response.hovered() && self.enabled;
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        let ctx = ui.ctx().clone();
        let hover_t = ctx.animate_bool_with_time(response.id.with("hover"), hovered, theme::ANIM_FAST);
        let radius = theme::radius_sm();
        let lifted = rect.translate(egui::vec2(0.0, -theme::LIFT * hover_t));
        let painter = ui.painter();

        let (fill, text_color, border) = match (self.kind, self.enabled) {
            (Kind::Primary, true) => (
                theme::mix(theme::ACCENT, theme::ACCENT_HOVER, hover_t),
                theme::TEXT,
                Stroke::NONE,
            ),
            (Kind::Primary, false) => (theme::SURFACE_RAISED, theme::TEXT_FAINT, Stroke::NONE),
            (Kind::Ghost, true) => (
                theme::mix(theme::SURFACE_RAISED, theme::SURFACE_HOVER, hover_t),
                theme::mix(theme::TEXT, theme::ACCENT_HOVER, hover_t),
                Stroke::new(1.0, theme::mix(theme::BORDER_STRONG, theme::ACCENT, hover_t)),
            ),
            (Kind::Ghost, false) => (theme::SURFACE, theme::TEXT_FAINT, Stroke::new(1.0, theme::BORDER)),
        };

        // Soft halo: hover glow plus the external pulse for the primary action.
        if self.enabled && self.kind == Kind::Primary {
            let strength = (0.10 * hover_t + 0.22 * self.glow).clamp(0.0, 1.0);
            if strength > 0.0 {
                for i in (1..=3).rev() {
                    let grow = i as f32 * 3.0;
                    let a = strength / i as f32;
                    painter.rect_filled(
                        lifted.expand(grow),
                        egui::CornerRadius::same(theme::RADIUS_SM + grow as u8),
                        theme::with_alpha(theme::ACCENT, a),
                    );
                }
            }
        }

        painter.rect(lifted, radius, fill, border, egui::StrokeKind::Inside);
        painter.text(
            lifted.center(),
            Align2::CENTER_CENTER,
            self.label,
            font,
            text_color,
        );
        response
    }
}

impl egui::Widget for AccentButton<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        self.show(ui)
    }
}
