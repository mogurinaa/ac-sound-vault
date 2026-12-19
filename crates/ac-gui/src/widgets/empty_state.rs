//! Centred illustration with title, body and optional actions. Fills its area.

use eframe::egui::{self, Color32, Sense, Stroke};

use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    /// Static record: used when nothing is selected or nothing was found.
    Vinyl,
    /// Animated equaliser bars: used while searching.
    Pulse,
}

pub fn empty_state(
    ui: &mut egui::Ui,
    art: Art,
    title: &str,
    body: &str,
    actions: impl FnOnce(&mut egui::Ui),
) {
    ui.centered_and_justified(|ui| {
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(120.0, 96.0), Sense::hover());
            let painter = ui.painter();
            let c = rect.center();
            match art {
                Art::Vinyl => {
                    painter.circle_filled(c, 44.0, theme::SURFACE_RAISED);
                    painter.circle_stroke(c, 44.0, Stroke::new(1.0, theme::BORDER_STRONG));
                    for r in [34.0, 26.0] {
                        painter.circle_stroke(c, r, Stroke::new(1.0, theme::BORDER));
                    }
                    painter.circle_filled(c, 12.0, theme::ACCENT);
                    painter.circle_filled(c, 2.5, theme::SURFACE);
                }
                Art::Pulse => {
                    let t = ui.ctx().input(|i| i.time) as f32;
                    for i in 0..5 {
                        let phase = t * 4.0 + i as f32 * 0.9;
                        let h = 18.0 + 44.0 * (0.5 + 0.5 * phase.sin());
                        let x = c.x + (i as f32 - 2.0) * 16.0;
                        let bar = egui::Rect::from_center_size(egui::pos2(x, c.y), egui::vec2(8.0, h));
                        let color: Color32 = theme::mix(theme::ACCENT_DEEP, theme::ACCENT, 0.5 + 0.5 * phase.sin());
                        painter.rect_filled(bar, egui::CornerRadius::same(4), color);
                    }
                    ui.ctx().request_repaint();
                }
            }
            ui.add_space(theme::XL);
            ui.label(egui::RichText::new(title).heading().color(theme::TEXT));
            ui.add_space(theme::XS);
            ui.label(egui::RichText::new(body).color(theme::TEXT_DIM));
            ui.add_space(theme::LG);
            actions(ui);
        });
    });
}
