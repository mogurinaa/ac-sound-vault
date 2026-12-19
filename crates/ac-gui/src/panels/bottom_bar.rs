//! Bottom bar: output folder, overwrite switch, progress with status, Cancel and the Extract action.

use eframe::egui::{self, RichText};

use crate::app::App;
use crate::format;
use crate::theme;
use crate::widgets::accent_button::AccentButton;
use crate::widgets::card::card;
use crate::widgets::progress_bar::ProgressBar;
use crate::widgets::toggle::switch;
use crate::worker::PickTarget;

enum Action {
    None,
    Browse,
    Extract,
    Cancel,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let mut action = Action::None;

    card(ui, |ui| {
        ui.set_min_width(ui.available_width());

        ui.horizontal(|ui| {
            ui.label(RichText::new("Output folder").small().color(theme::TEXT_DIM));
            ui.add_space(theme::SM);
            let width = (ui.available_width() - 340.0).max(200.0);
            ui.add_sized(
                [width, 32.0],
                egui::TextEdit::singleline(&mut app.out_dir)
                    .hint_text("Folder to copy into")
                    .margin(egui::Margin::symmetric(10, 6)),
            );
            if ui.add(AccentButton::ghost("Browse")).clicked() {
                action = Action::Browse;
            }
            ui.add_space(theme::LG);
            switch(ui, &mut app.overwrite, "Overwrite existing");
        });

        ui.add_space(theme::MD);
        let (fraction, running) = match &app.run {
            Some(run) if run.files_total > 0 => (run.files_done as f32 / run.files_total as f32, true),
            Some(_) => (0.0, true),
            None if app.result.is_some() => (1.0, false),
            None => (0.0, false),
        };
        ProgressBar::new(fraction).active(running).show(ui);

        ui.add_space(theme::MD);
        ui.horizontal(|ui| {
            let status = status_text(app);
            ui.add(
                egui::Label::new(RichText::new(status).color(theme::TEXT_DIM)).truncate(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let n = app.selected.len();
                let ready = app.can_extract();
                let pulse = if ready {
                    0.5 + 0.5 * (app.now as f32 * 3.0).sin()
                } else {
                    0.0
                };
                let label = format!("Extract {}", format::cars(n));
                if ui
                    .add(AccentButton::primary(&label).big().enabled(ready).glow(pulse))
                    .clicked()
                {
                    action = Action::Extract;
                }
                if let Some(run) = &app.run {
                    let cancel = AccentButton::ghost("Cancel").enabled(!run.cancelling);
                    if ui.add(cancel).clicked() {
                        action = Action::Cancel;
                    }
                }
            });
        });
    });

    match action {
        Action::None => {}
        Action::Browse => app.request_pick(&ctx, PickTarget::Output),
        Action::Extract => app.start_extract(&ctx),
        Action::Cancel => app.cancel_run(),
    }
}

fn status_text(app: &App) -> String {
    if let Some(run) = &app.run {
        if run.cancelling {
            return "Cancelling...".to_string();
        }
        return format!(
            "Copying {} · {} of {} files",
            run.current,
            run.files_done,
            run.files_total
        );
    }
    if let Some(result) = &app.result {
        return format!(
            "Copied {} into {}",
            format::files(result.copied),
            result.out_dir.display()
        );
    }
    if app.selected.is_empty() {
        return "Tick cars on the left to choose what to copy".to_string();
    }
    let (files, bytes) = app.selection_totals();
    format!("{} to copy · {}", format::files(files), format::bytes(bytes))
}
