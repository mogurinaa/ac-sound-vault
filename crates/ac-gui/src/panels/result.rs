//! Result card shown after an extraction finishes: counts, open-folder and dismiss.

use eframe::egui::{self, RichText};

use crate::app::App;
use crate::format;
use crate::theme;
use crate::widgets::accent_button::AccentButton;
use crate::widgets::card::card;
use crate::widgets::pill::{Pill, PillIcon};

pub enum Action {
    None,
    Dismiss,
    OpenFolder,
}

pub fn show(app: &App, ui: &mut egui::Ui) -> Action {
    let Some(result) = app.result.as_ref() else {
        return Action::None;
    };

    let appear = ui
        .ctx()
        .animate_bool_with_time(ui.scope_id().with("result_card"), true, theme::ANIM_MEDIUM);

    let mut action = Action::None;
    ui.scope(|ui| {
        // Fade only this card; the opacity is scoped so later widgets stay opaque.
        ui.multiply_opacity(appear);
        card(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (title, color, icon) = if result.cancelled {
                    ("Cancelled", theme::WARN, PillIcon::Dot)
                } else if result.failed > 0 {
                    ("Finished with errors", theme::DANGER, PillIcon::Cross)
                } else {
                    ("All done", theme::SUCCESS, PillIcon::Check)
                };
                Pill::new(title, color).icon(icon).show(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(AccentButton::ghost("Dismiss")).clicked() {
                        action = Action::Dismiss;
                    }
                    if ui.add(AccentButton::primary("Open folder")).clicked() {
                        action = Action::OpenFolder;
                    }
                });
            });
            ui.add_space(theme::SM);
            ui.horizontal(|ui| {
                count(ui, "Copied", result.copied, theme::SUCCESS);
                count(ui, "Skipped", result.skipped, theme::TEXT_DIM);
                let failed_color = if result.failed > 0 { theme::DANGER } else { theme::TEXT_DIM };
                count(ui, "Failed", result.failed, failed_color);
                ui.label(RichText::new(format::bytes(result.bytes_copied)).color(theme::TEXT_DIM));
            });
        });
    });
    action
}

fn count(ui: &mut egui::Ui, label: &str, n: usize, color: egui::Color32) {
    ui.label(RichText::new(n.to_string()).strong().color(color));
    ui.label(RichText::new(label).color(theme::TEXT_DIM));
    ui.add_space(theme::LG);
}

/// Opens the output folder in Explorer. Failures are ignored: the path is already shown.
pub fn open_folder(app: &App) {
    if let Some(result) = app.result.as_ref() {
        let _ = std::process::Command::new("explorer")
            .arg(&result.out_dir)
            .spawn();
    }
}
