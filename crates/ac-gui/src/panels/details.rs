//! Right panel: result card (after a run), summary card, and the focused car's file list.

use eframe::egui::{self, RichText};

use crate::app::App;
use crate::format;
use crate::panels::result;
use crate::theme;
use crate::widgets::accent_button::AccentButton;
use crate::widgets::card::card;
use crate::widgets::empty_state::{empty_state, Art};

enum Action {
    None,
    ToggleFocused,
    ToggleIgnoreFocused,
    Dismiss,
    OpenFolder,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let mut action = Action::None;

    ui.vertical(|ui| {
        if app.result.is_some() {
            match result::show(app, ui) {
                result::Action::None => {}
                result::Action::Dismiss => action = Action::Dismiss,
                result::Action::OpenFolder => action = Action::OpenFolder,
            }
            ui.add_space(theme::MD);
        }
        summary(app, ui);
        ui.add_space(theme::MD);
        if let Some(a) = details_card(app, ui) {
            action = a;
        }
    });

    match action {
        Action::None => {}
        Action::ToggleFocused => {
            if let Some(name) = app.focus.clone() {
                app.toggle(&name);
            }
        }
        Action::ToggleIgnoreFocused => {
            if let Some(name) = app.focus.clone() {
                let now = !app.is_ignored(&name);
                app.set_ignored(&name, now);
            }
        }
        Action::Dismiss => app.result = None,
        Action::OpenFolder => result::open_folder(app),
    }
}

fn summary(app: &App, ui: &mut egui::Ui) {
    let (files, bytes) = app.selection_totals();
    let selected = app.selected_cars().len();
    card(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.columns(4, |cols| {
            stat(&mut cols[0], "Modded cars", &app.modded_count().to_string());
            stat(&mut cols[1], "Selected", &format::cars(selected));
            stat(&mut cols[2], "Files", &files.to_string());
            stat(&mut cols[3], "Total size", &format::bytes(bytes));
        });
    });
}

fn stat(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).small().color(theme::TEXT_DIM));
        ui.label(RichText::new(value).heading().strong().color(theme::TEXT));
    });
}

/// The focused car's details card. Fills the remaining height.
fn details_card(app: &App, ui: &mut egui::Ui) -> Option<Action> {
    let mut action = None;
    let focused = app.focus.as_ref().and_then(|name| app.cars.iter().find(|c| &c.name == name));

    card(ui, |ui| {
        ui.set_min_height(ui.available_height());
        ui.set_min_width(ui.available_width());

        let Some(car) = focused else {
            empty_state(
                ui,
                Art::Vinyl,
                "Select a car",
                "Click a car on the left to see its sound files.",
                |_| {},
            );
            return;
        };

        let fade = ((app.now - app.focus_changed_at) / 0.25).clamp(0.0, 1.0) as f32;
        if fade < 1.0 {
            ui.ctx().request_repaint();
        }
        ui.multiply_opacity(fade);

        let is_selected = app.selected.contains(&car.name);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(&car.name).heading().strong().color(theme::TEXT));
                ui.add(
                    egui::Label::new(
                        RichText::new(car.sfx_dir.display().to_string())
                            .small()
                            .color(theme::TEXT_DIM),
                    )
                    .truncate(),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ignored = app.is_ignored(&car.name);
                let ignore_label = if ignored { "Unignore" } else { "Ignore" };
                if ui.add(AccentButton::ghost(ignore_label)).clicked() {
                    action = Some(Action::ToggleIgnoreFocused);
                }
                if !ignored {
                    let label = if is_selected { "Remove" } else { "Add to pack" };
                    if ui.add(AccentButton::ghost(label)).clicked() {
                        action = Some(Action::ToggleFocused);
                    }
                }
            });
        });
        ui.add_space(theme::SM);
        ui.label(
            RichText::new(format!(
                "{} · {}",
                format::files(car.files.len()),
                format::bytes(car.total_size())
            ))
            .color(theme::TEXT_DIM),
        );
        ui.add_space(theme::SM);

        if car.files.is_empty() {
            empty_state(ui, Art::Vinyl, "No sfx files", "This car has an empty sfx folder.", |_| {});
            return;
        }

        let rows = car.files.len();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, 26.0, rows, |ui, range| {
                for file in &car.files[range] {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(file.relative.display().to_string())
                                    .monospace()
                                    .color(theme::TEXT),
                            )
                            .truncate(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format::bytes(file.size)).color(theme::TEXT_DIM),
                            );
                        });
                    });
                }
            });
    });
    action
}
