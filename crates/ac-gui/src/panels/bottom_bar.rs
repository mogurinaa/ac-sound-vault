//! Bottom bar: archive path, format selector, overwrite switch, progress with status, Cancel and the Pack action.

use ac_pack::{Format, Phase};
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
    Pack,
    Cancel,
    SetFormat(Format),
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let mut action = Action::None;

    card(ui, |ui| {
        ui.set_min_width(ui.available_width());

        ui.horizontal(|ui| {
            ui.label(RichText::new("Archive").small().color(theme::TEXT_DIM));
            ui.add_space(theme::SM);
            let width = (ui.available_width() - 340.0).max(200.0);
            ui.add_sized(
                [width, 32.0],
                egui::TextEdit::singleline(&mut app.out_path)
                    .hint_text("Archive file to create (.rar or .7z)")
                    .margin(egui::Margin::symmetric(10, 6)),
            );
            if ui.add(AccentButton::ghost("Browse")).clicked() {
                action = Action::Browse;
            }
            ui.add_space(theme::LG);
            switch(ui, &mut app.overwrite, "Overwrite existing");
        });

        ui.add_space(theme::SM);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Format").small().color(theme::TEXT_DIM));
            ui.add_space(theme::SM);
            for (label, f) in [("Auto", Format::Auto), ("RAR", Format::Rar), ("7z", Format::SevenZ)] {
                let b = if app.format == f { AccentButton::primary(label) } else { AccentButton::ghost(label) };
                if ui.add(b.enabled(!app.is_running())).clicked() {
                    action = Action::SetFormat(f);
                }
            }
            ui.add_space(theme::SM);
            let (text, color) = packer_status(app);
            ui.label(RichText::new(text).color(color));
        });

        ui.add_space(theme::MD);
        let (fraction, running) = match &app.run {
            Some(run) => (fraction(&run.phase), true),
            None if app.result.as_ref().is_some_and(|r| r.error.is_none() && !r.cancelled) => (1.0, false),
            None => (0.0, false),
        };
        ProgressBar::new(fraction).active(running).show(ui);

        ui.add_space(theme::MD);
        ui.horizontal(|ui| {
            let status = status_text(app);
            ui.add(egui::Label::new(RichText::new(status).color(theme::TEXT_DIM)).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let n = app.selected_cars().len();
                let ready = app.can_pack();
                let pulse = if ready { 0.5 + 0.5 * (app.now as f32 * 3.0).sin() } else { 0.0 };
                let label = format!("Pack {}", format::cars(n));
                if ui.add(AccentButton::primary(&label).big().enabled(ready).glow(pulse)).clicked() {
                    action = Action::Pack;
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
        Action::Pack => app.start_pack(&ctx),
        Action::Cancel => app.cancel_run(),
        Action::SetFormat(f) => app.set_format(f),
    }
}

/// Bar fill: staging is determinate; compressing is full + shimmer unless the packer reports bytes.
fn fraction(phase: &Phase) -> f32 {
    match phase {
        Phase::Staging { done, total } if *total > 0 => *done as f32 / *total as f32,
        Phase::Compressing { done: Some(d), total } if *total > 0 => *d as f32 / *total as f32,
        Phase::Staging { .. } => 0.0,
        _ => 1.0,
    }
}

fn packer_status(app: &App) -> (String, egui::Color32) {
    match (&app.rar, app.format) {
        (Some(_), Format::SevenZ) => ("Using built-in 7z".into(), theme::TEXT_DIM),
        (Some(_), _) => ("WinRAR found \u{2713}".into(), theme::SUCCESS),
        (None, _) => ("WinRAR not found \u{2013} 7z built in will be used".into(), theme::WARN),
    }
}

fn status_text(app: &App) -> String {
    if let Some(run) = &app.run {
        if run.cancelling {
            return "Cancelling...".to_string();
        }
        return match &run.phase {
            Phase::Staging { done, total } => format!("Staging {done} of {total} files"),
            Phase::Compressing { .. } => format!(
                "Compressing with {}...",
                if app.effective_format() == Format::Rar { "RAR" } else { "7z" }
            ),
            Phase::Done => "Finishing...".to_string(),
        };
    }
    if let Some(result) = &app.result {
        return match (&result.error, result.cancelled) {
            (Some(e), _) => format!("Failed: {e}"),
            (None, true) => "Cancelled".to_string(),
            (None, false) => format!("Packed {} into {}", format::files(result.files), result.archive.display()),
        };
    }
    if app.selected_cars().is_empty() {
        return "Tick cars on the left to choose what to pack".to_string();
    }
    let (files, bytes) = app.selection_totals();
    format!("{} to pack \u{b7} {}", format::files(files), format::bytes(bytes))
}
