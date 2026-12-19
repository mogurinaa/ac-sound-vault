//! Card container. Cards never nest; they group one concern each.

use eframe::egui;

use crate::theme;

/// Draws `add` inside a standard card and returns its response.
pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    theme::card_frame().show(ui, add)
}
