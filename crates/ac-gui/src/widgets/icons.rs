//! Painted icons. Glyph-free, so they render with any font.

use eframe::egui::{self, Color32, Pos2, Stroke};

/// Check mark centred on `center`, `size` is the box it fits in.
pub fn check(painter: &egui::Painter, center: Pos2, size: f32, color: Color32, width: f32) {
    let s = size;
    let p = |x: f32, y: f32| Pos2::new(center.x + x * s, center.y + y * s);
    let stroke = Stroke::new(width, color);
    painter.line_segment([p(-0.32, 0.02), p(-0.08, 0.26)], stroke);
    painter.line_segment([p(-0.08, 0.26), p(0.34, -0.24)], stroke);
}

/// Cross centred on `center`.
pub fn cross(painter: &egui::Painter, center: Pos2, size: f32, color: Color32, width: f32) {
    let s = size * 0.3;
    let stroke = Stroke::new(width, color);
    painter.line_segment(
        [center + egui::vec2(-s, -s), center + egui::vec2(s, s)],
        stroke,
    );
    painter.line_segment(
        [center + egui::vec2(-s, s), center + egui::vec2(s, -s)],
        stroke,
    );
}
