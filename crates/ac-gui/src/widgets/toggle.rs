//! Animated on/off switch with a clickable label. Returns true when toggled.

use eframe::egui::{self, Sense, Stroke};

use crate::theme;

pub fn switch(ui: &mut egui::Ui, value: &mut bool, label: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(40.0, 22.0), Sense::click());
        if response.clicked() {
            *value = !*value;
            changed = true;
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let t = ui
            .ctx()
            .animate_bool_with_time(response.id, *value, theme::ANIM_FAST);
        let painter = ui.painter();
        painter.rect(
            rect,
            egui::CornerRadius::same(11),
            theme::mix(theme::SURFACE_RAISED, theme::ACCENT, t),
            Stroke::new(1.0, theme::mix(theme::BORDER_STRONG, theme::ACCENT, t)),
            egui::StrokeKind::Inside,
        );
        let knob_x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
        painter.circle_filled(egui::pos2(knob_x, rect.center().y), 8.0, theme::TEXT);

        let label_resp = ui.add(
            egui::Label::new(egui::RichText::new(label).color(theme::TEXT)).sense(Sense::click()),
        );
        if label_resp.clicked() {
            *value = !*value;
            changed = true;
        }
    });
    changed
}
