//! Left panel: search, bulk select, and the scrollable car list that fills the height.

use eframe::egui::{self, RichText};

use crate::app::{App, Locate};
use crate::format;
use crate::theme;
use crate::widgets::accent_button::AccentButton;
use crate::widgets::card::card;
use crate::widgets::checkbox_row::{car_row, CarRow, RowAction};
use crate::widgets::empty_state::{empty_state, Art};
use crate::widgets::toggle::switch;
use crate::worker::PickTarget;

enum Action {
    None,
    Focus(String),
    Toggle(String),
    Unignore(String),
    AskSnapshot(bool),
    ConfirmSnapshot,
    SetVisible(bool),
    OpenEdit,
    Pick,
    Scan,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let mut action = Action::None;
    let visible = app.visible();

    card(ui, |ui| {
        ui.set_min_height(ui.available_height());
        ui.set_min_width(ui.available_width());

        ui.horizontal(|ui| {
            ui.label(RichText::new("Cars").heading().strong().color(theme::TEXT));
            ui.label(
                RichText::new(format!("{} modded", app.modded_count()))
                    .small()
                    .color(theme::TEXT_DIM),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let enabled = !visible.is_empty();
                if ui.add(AccentButton::ghost("None").enabled(enabled)).clicked() {
                    action = Action::SetVisible(false);
                }
                if ui.add(AccentButton::ghost("All").enabled(enabled)).clicked() {
                    action = Action::SetVisible(true);
                }
            });
        });

        ui.add_space(theme::SM);
        ui.horizontal(|ui| {
            let n = app.ignored_count();
            switch(ui, &mut app.show_ignored, &format!("Show ignored ({n})"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let enabled = !app.cars.is_empty() && !app.scanning;
                if ui.add(AccentButton::ghost("Snapshot as ignore list").enabled(enabled)).clicked() {
                    action = Action::AskSnapshot(!app.confirm_snapshot);
                }
            });
        });
        if app.confirm_snapshot {
            ui.add_space(theme::SM);
            ui.label(
                RichText::new(format!(
                    "Treat all {} installed cars as stock and hide them? Cars added later stay visible.",
                    app.cars.len()
                ))
                .color(theme::WARN),
            );
            ui.add_space(theme::XS);
            ui.horizontal(|ui| {
                if ui.add(AccentButton::primary("Yes, snapshot")).clicked() {
                    action = Action::ConfirmSnapshot;
                }
                if ui.add(AccentButton::ghost("Cancel")).clicked() {
                    action = Action::AskSnapshot(false);
                }
            });
        }
        ui.add_space(theme::SM);
        ui.add(
            egui::TextEdit::singleline(&mut app.search)
                .hint_text("Search cars")
                .desired_width(f32::INFINITY)
                .margin(egui::Margin::symmetric(10, 8)),
        );
        ui.add_space(theme::SM);

        if let Some(err) = &app.scan_error {
            ui.label(RichText::new(err).color(theme::DANGER));
            ui.add_space(theme::SM);
        }

        if app.cars.is_empty() {
            empty_cars(ui, app, &mut action);
            return;
        }
        if visible.is_empty() {
            if app.search.trim().is_empty() {
                empty_state(
                    ui,
                    Art::Vinyl,
                    "No modded cars",
                    &format!(
                        "All {} installed cars are on the ignore list. Turn on \"Show ignored\" to review them.",
                        app.cars.len()
                    ),
                    |_| {},
                );
            } else {
                empty_state(
                    ui,
                    Art::Vinyl,
                    "No matches",
                    &format!("Nothing matches \"{}\"", app.search.trim()),
                    |_| {},
                );
            }
            return;
        }

        let now = app.now;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (n, &idx) in visible.iter().enumerate() {
                    let car = &app.cars[idx];
                    let files = format::files(car.files.len());
                    let size = format::bytes(car.total_size());
                    let fade_in = ((now - app.loaded_at - n as f64 * 0.035) / 0.35).clamp(0.0, 1.0);
                    if fade_in < 1.0 {
                        ui.ctx().request_repaint();
                    }
                    let row = CarRow {
                        name: &car.name,
                        files: &files,
                        size: &size,
                        checked: app.selected.contains(&car.name),
                        focused: app.focus.as_deref() == Some(car.name.as_str()),
                        ignored: app.is_ignored(&car.name),
                    };
                    let outcome = ui
                        .scope(|ui| {
                            ui.multiply_opacity(fade_in as f32);
                            car_row(ui, &row)
                        })
                        .inner;
                    match outcome {
                        RowAction::None => {}
                        RowAction::Toggle => action = Action::Toggle(car.name.clone()),
                        RowAction::Focus => action = Action::Focus(car.name.clone()),
                        RowAction::Unignore => action = Action::Unignore(car.name.clone()),
                    }
                    ui.add_space(theme::XS);
                }
            });
    });

    match action {
        Action::None => {}
        Action::Focus(name) => app.set_focus(&name),
        Action::Toggle(name) => app.toggle(&name),
        Action::Unignore(name) => app.set_ignored(&name, false),
        Action::AskSnapshot(on) => app.confirm_snapshot = on,
        Action::ConfirmSnapshot => app.snapshot_installed(),
        Action::SetVisible(on) => app.set_visible_selected(on),
        Action::OpenEdit => app.path_edit = Some(app.ac_root().unwrap_or("").to_string()),
        Action::Pick => app.request_pick(&ctx, PickTarget::AcRoot),
        Action::Scan => app.start_deep_scan(&ctx),
    }
}

/// Empty states for the list: searching, not found, scanning, error or no cars.
fn empty_cars(ui: &mut egui::Ui, app: &App, action: &mut Action) {
    match (&app.locate, app.scanning) {
        (Locate::Searching, _) => empty_state(
            ui,
            Art::Pulse,
            if app.deep_scanning { "Scanning your drives" } else { "Looking for Assetto Corsa" },
            if app.deep_scanning {
                "Searching every drive for an assettocorsa folder. This can take a minute..."
            } else {
                "Checking Steam libraries on this PC..."
            },
            |_| {},
        ),
        (_, true) => empty_state(
            ui,
            Art::Pulse,
            "Scanning cars",
            "Reading content\\cars...",
            |_| {},
        ),
        (Locate::Missing, _) => empty_state(
            ui,
            Art::Vinyl,
            "Assetto Corsa not found",
            "Steam did not report an install. Scan your drives or point to the folder yourself.",
            |ui| {
                ui.horizontal(|ui| {
                    if ui.add(AccentButton::primary("Scan drives")).clicked() {
                        *action = Action::Scan;
                    }
                    if ui.add(AccentButton::ghost("Choose folder")).clicked() {
                        *action = Action::OpenEdit;
                    }
                    if ui.add(AccentButton::ghost("Browse")).clicked() {
                        *action = Action::Pick;
                    }
                });
            },
        ),
        _ => empty_state(
            ui,
            Art::Vinyl,
            "No cars with sfx found",
            "This content\\cars folder has no car with an sfx folder.",
            |_| {},
        ),
    }
}
