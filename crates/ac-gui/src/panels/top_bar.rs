//! Title, detected Assetto Corsa path with status pill, and the change/re-detect controls.

use std::path::PathBuf;

use eframe::egui::{self, RichText};

use crate::app::{App, Locate};
use crate::theme;
use crate::widgets::accent_button::AccentButton;
use crate::widgets::card::card;
use crate::widgets::pill::{Pill, PillIcon};
use crate::worker::PickTarget;

enum Action {
    None,
    Apply(PathBuf),
    Pick,
    OpenEdit,
    CloseEdit,
    Redetect,
    Scan,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let mut action = Action::None;

    ui.horizontal(|ui| {
        brand(ui);
        ui.add_space(theme::LG);
        card(ui, |ui| {
            ui.set_min_width(ui.available_width());
            action = match app.path_edit.as_mut() {
                Some(text) => edit_row(ui, text),
                None => status_row(ui, &app.locate, app.ac_root()),
            };
        });
    });
    if let Some(notice) = &app.notice {
        ui.add_space(theme::XS);
        ui.label(RichText::new(notice).color(theme::DANGER));
    }

    match action {
        Action::None => {}
        Action::Apply(path) => app.apply_manual_path(&ctx, path),
        Action::Pick => app.request_pick(&ctx, PickTarget::AcRoot),
        Action::OpenEdit => {
            app.path_edit = Some(app.ac_root().unwrap_or("").to_string());
        }
        Action::CloseEdit => app.path_edit = None,
        Action::Redetect => app.start_detect(&ctx),
        Action::Scan => app.start_deep_scan(&ctx),
    }
}

fn brand(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        let (dot, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
        ui.painter().circle_filled(dot.center(), 6.0, theme::ACCENT);
        ui.vertical(|ui| {
            ui.label(RichText::new("AC Sound Vault").heading().strong().color(theme::TEXT));
            ui.label(RichText::new("Every modded car sound, one archive").small().color(theme::TEXT_DIM));
        });
    });
}

fn status_row(ui: &mut egui::Ui, locate: &Locate, root: Option<&str>) -> Action {
    let mut action = Action::None;
    let (label, color, icon) = match locate {
        Locate::Searching => ("Searching".to_string(), theme::WARN, PillIcon::Dot),
        Locate::Ready(l) if l.source == "manual" => ("Set manually".to_string(), theme::SUCCESS, PillIcon::Check),
        Locate::Ready(l) => (format!("Detected via {}", l.source), theme::SUCCESS, PillIcon::Check),
        Locate::Missing => ("Not found".to_string(), theme::DANGER, PillIcon::Cross),
    };
    ui.horizontal(|ui| {
        Pill::new(&label, color).icon(icon).show(ui);
        ui.add_space(theme::SM);
        let path_text = match (locate, root) {
            (Locate::Ready(_), Some(path)) => path.to_string(),
            (Locate::Searching, _) => "Looking in Steam libraries...".to_string(),
            _ => "Assetto Corsa folder not set".to_string(),
        };
        let color = if root.is_some() { theme::TEXT } else { theme::TEXT_DIM };
        let width = (ui.available_width() - 260.0).max(120.0);
        ui.add_sized(
            [width, 22.0],
            egui::Label::new(RichText::new(path_text).color(color)).truncate(),
        );
        if ui.add(AccentButton::ghost("Change").enabled(true)).clicked() {
            action = Action::OpenEdit;
        }
        if locate != &Locate::Searching && ui.add(AccentButton::ghost("Re-detect")).clicked() {
            action = Action::Redetect;
        }
        if matches!(locate, Locate::Missing) && ui.add(AccentButton::primary("Scan drives")).clicked() {
            action = Action::Scan;
        }
    });
    action
}

fn edit_row(ui: &mut egui::Ui, text: &mut String) -> Action {
    let mut action = Action::None;
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 330.0).max(160.0);
        let edit = ui.add_sized(
            [width, 32.0],
            egui::TextEdit::singleline(text)
                .hint_text("Assetto Corsa folder or Steam library")
                .margin(egui::Margin::symmetric(10, 6)),
        );
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.add(AccentButton::primary("Use this folder")).clicked() || enter {
            action = Action::Apply(PathBuf::from(text.trim()));
        }
        if ui.add(AccentButton::ghost("Browse")).clicked() {
            action = Action::Pick;
        }
        if ui.add(AccentButton::ghost("Cancel")).clicked() {
            action = Action::CloseEdit;
        }
    });
    action
}
