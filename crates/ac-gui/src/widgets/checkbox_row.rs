//! One car in the list: checkbox, name, file count, size. Animated hover and selection.

use eframe::egui::{self, Rect, Sense};

use crate::theme;
use crate::widgets::icons;

pub struct CarRow<'a> {
    pub name: &'a str,
    pub files: &'a str,
    pub size: &'a str,
    pub checked: bool,
    pub focused: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowAction {
    None,
    /// The checkbox was clicked.
    Toggle,
    /// The row body was clicked: show details for this car.
    Focus,
}

const ROW_HEIGHT: f32 = 60.0;
const BOX: f32 = 18.0;

pub fn car_row(ui: &mut egui::Ui, row: &CarRow<'_>) -> RowAction {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    let ctx = ui.ctx().clone();
    let hovered = response.hovered();
    if hovered {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let hover_t = ctx.animate_bool_with_time(response.id.with("hover"), hovered, theme::ANIM_FAST);
    let sel_t = ctx.animate_bool_with_time(response.id.with("sel"), row.checked, theme::ANIM_MEDIUM);
    let focus_t = ctx.animate_bool_with_time(response.id.with("focus"), row.focused, theme::ANIM_MEDIUM);

    let painter = ui.painter();
    let base = theme::mix(theme::SURFACE, theme::SURFACE_HOVER, hover_t);
    let bg = theme::mix(base, theme::ACCENT_SUBTLE, sel_t);
    painter.rect(
        rect,
        theme::radius_sm(),
        bg,
        egui::Stroke::new(1.0, theme::mix(theme::BORDER, theme::ACCENT, focus_t)),
        egui::StrokeKind::Inside,
    );
    if focus_t > 0.01 {
        let bar = Rect::from_min_size(
            rect.min + egui::vec2(0.0, 10.0),
            egui::vec2(3.0, ROW_HEIGHT - 20.0),
        );
        painter.rect_filled(bar, egui::CornerRadius::same(2), theme::with_alpha(theme::ACCENT, focus_t));
    }

    let box_rect = Rect::from_center_size(
        egui::pos2(rect.left() + 28.0, rect.center().y),
        egui::vec2(BOX, BOX),
    );
    painter.rect(
        box_rect,
        egui::CornerRadius::same(5),
        theme::mix(theme::SURFACE_RAISED, theme::ACCENT, sel_t),
        egui::Stroke::new(1.0, theme::mix(theme::BORDER_STRONG, theme::ACCENT, sel_t)),
        egui::StrokeKind::Inside,
    );
    if sel_t > 0.01 {
        icons::check(painter, box_rect.center(), 12.0, theme::with_alpha(theme::TEXT, sel_t), 2.0);
    }

    let text_left = rect.left() + 54.0;
    let size_font = egui::FontId::proportional(theme::TEXT_BODY);
    let size_galley = painter.layout_no_wrap(row.size.to_string(), size_font.clone(), theme::TEXT_DIM);
    let size_left = rect.right() - 18.0 - size_galley.size().x;
    let name_clip = Rect::from_min_max(rect.min, egui::pos2(size_left - theme::SM, rect.max.y));
    let name_painter = painter.with_clip_rect(name_clip);
    name_painter.text(
        egui::pos2(text_left, rect.top() + 12.0),
        egui::Align2::LEFT_TOP,
        row.name,
        egui::FontId::proportional(theme::TEXT_BODY),
        theme::TEXT,
    );
    name_painter.text(
        egui::pos2(text_left, rect.top() + 34.0),
        egui::Align2::LEFT_TOP,
        row.files,
        egui::FontId::proportional(theme::TEXT_SMALL),
        theme::TEXT_DIM,
    );
    painter.text(
        egui::pos2(rect.right() - 18.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        row.size,
        size_font,
        theme::TEXT_DIM,
    );

    if !response.clicked() {
        return RowAction::None;
    }
    match response.interact_pointer_pos() {
        Some(p) if box_rect.expand(8.0).contains(p) => RowAction::Toggle,
        _ => RowAction::Focus,
    }
}
