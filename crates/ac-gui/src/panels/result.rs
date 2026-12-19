//! Result card shown after a pack finishes: archive path, sizes, open-folder and dismiss.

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
            let ok = result.error.is_none() && !result.cancelled;
            ui.horizontal(|ui| {
                let (title, color, icon) = if result.error.is_some() {
                    ("Failed", theme::DANGER, PillIcon::Cross)
                } else if result.cancelled {
                    ("Cancelled", theme::WARN, PillIcon::Dot)
                } else if result.failed > 0 {
                    ("Packed with errors", theme::WARN, PillIcon::Cross)
                } else {
                    ("All done", theme::SUCCESS, PillIcon::Check)
                };
                Pill::new(title, color).icon(icon).show(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(AccentButton::ghost("Dismiss")).clicked() {
                        action = Action::Dismiss;
                    }
                    if ok && ui.add(AccentButton::primary("Open folder")).clicked() {
                        action = Action::OpenFolder;
                    }
                });
            });
            ui.add_space(theme::SM);
            if let Some(e) = &result.error {
                ui.label(RichText::new(e).color(theme::DANGER));
            } else if ok {
                ui.add(
                    egui::Label::new(RichText::new(result.archive.display().to_string()).color(theme::TEXT))
                        .truncate(),
                );
                ui.add_space(theme::XS);
                ui.horizontal(|ui| {
                    stat(ui, &format::files(result.files), theme::TEXT);
                    stat(ui, &format!("{} original", format::bytes(result.original_bytes)), theme::TEXT_DIM);
                    stat(ui, &format!("{} {}", format::bytes(result.archive_bytes), result.packer), theme::TEXT);
                    stat(ui, &format!("{:.0}% saved", result.saved * 100.0), theme::SUCCESS);
                });
                if result.failed > 0 {
                    ui.label(RichText::new(format!("{} files could not be read", result.failed)).color(theme::WARN));
                }
            }
        });
    });
    action
}

fn stat(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    ui.label(RichText::new(text).strong().color(color));
    ui.add_space(theme::LG);
}

/// Opens the folder that holds the archive. Failures are ignored: the path is already shown.
pub fn open_folder(app: &App) {
    if let Some(result) = app.result.as_ref() {
        if let Some(dir) = result.archive.parent() {
            let _ = std::process::Command::new("explorer").arg(dir).spawn();
        }
    }
}
