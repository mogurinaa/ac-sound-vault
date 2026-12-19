//! Animated progress bar: eased fill, gradient-tinted fill and a shimmer band while active.

use eframe::egui::{self, Rect, Sense};

use crate::theme;

pub struct ProgressBar {
    fraction: f32,
    active: bool,
    height: f32,
}

impl ProgressBar {
    pub fn new(fraction: f32) -> Self {
        Self {
            fraction: fraction.clamp(0.0, 1.0),
            active: false,
            height: 14.0,
        }
    }

    /// Enables the shimmer band and keeps the UI repainting.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn show(self, ui: &mut egui::Ui) -> egui::Response {
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), self.height), Sense::hover());
        let ctx = ui.ctx().clone();
        let shown = ctx
            .animate_value_with_time(response.id.with("fill"), self.fraction, 0.35)
            .clamp(0.0, 1.0);
        let painter = ui.painter();
        let radius = egui::CornerRadius::same(self.height as u8 / 2);

        painter.rect(
            rect,
            radius,
            theme::SURFACE_RAISED,
            egui::Stroke::new(1.0, theme::BORDER),
            egui::StrokeKind::Inside,
        );

        let fill_w = rect.width() * shown;
        if fill_w < 1.0 {
            if self.active {
                ctx.request_repaint();
            }
            return response;
        }
        let fill = Rect::from_min_size(rect.min, egui::vec2(fill_w, self.height));
        painter.rect_filled(fill, radius, theme::ACCENT);
        // Lighter gradient cap on the leading edge.
        let cap = Rect::from_min_max(fill.right_top() - egui::vec2(fill_w.min(28.0), 0.0), fill.right_bottom());
        painter.rect_filled(cap, radius, theme::with_alpha(theme::ACCENT_HOVER, 0.6));

        if self.active {
            let t = ctx.input(|i| i.time) as f32;
            let band_w = 90.0_f32.min(fill_w.max(1.0));
            let travel = fill_w + band_w;
            let x = fill.left() - band_w + (t * 0.9).fract() * travel;
            let band = Rect::from_min_max(
                egui::pos2(x, fill.top()),
                egui::pos2(x + band_w, fill.bottom()),
            )
            .intersect(fill);
            let clipped = painter.with_clip_rect(fill);
            // Two soft layers: a wide faint halo and a brighter core.
            clipped.rect_filled(band.expand2(egui::vec2(10.0, 0.0)), radius, theme::with_alpha(egui::Color32::WHITE, 0.08));
            clipped.rect_filled(band, radius, theme::with_alpha(egui::Color32::WHITE, 0.22));
            ctx.request_repaint();
        }
        response
    }
}
