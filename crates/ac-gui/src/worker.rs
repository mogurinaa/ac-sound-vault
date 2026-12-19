//! Background tasks. Each task runs on its own std thread and reports back
//! through an mpsc channel, then wakes the UI with `request_repaint`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use ac_extract::{ExtractOptions, FileStatus, ProgressEvent, Report};
use ac_scan::Car;
use eframe::egui;

/// A located Assetto Corsa install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    pub root: PathBuf,
    pub source: &'static str,
}

/// Which field a folder dialog was opened for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickTarget {
    AcRoot,
    Output,
}

/// Outcome of a single file, as reported during extraction.
#[derive(Debug, Clone, Copy)]
pub enum FileOutcome {
    Copied(u64),
    Skipped,
    Failed,
}

#[derive(Debug)]
pub enum Msg {
    Detected(Option<Located>),
    Scanned {
        root: PathBuf,
        result: Result<Vec<Car>, String>,
    },
    Picked {
        target: PickTarget,
        path: PathBuf,
    },
    ExtractStarted {
        files: usize,
    },
    FileDone {
        name: String,
        outcome: FileOutcome,
    },
    ExtractFinished {
        report: Report,
        out_dir: PathBuf,
    },
}

/// Set while a native folder dialog is open.
static PICKER_OPEN: AtomicBool = AtomicBool::new(false);

/// Runs the built-in detection strategies off the UI thread.
pub fn detect(ctx: egui::Context, tx: Sender<Msg>, deep: bool) {
    std::thread::spawn(move || {
        let results = if deep {
            ac_locator::deep_scan(&std::sync::atomic::AtomicBool::new(false))
        } else {
            ac_locator::detect_all()
        };
        let found = results
            .into_iter()
            .next()
            .map(|d| Located {
                root: d.root,
                source: d.source,
            });
        let _ = tx.send(Msg::Detected(found));
        ctx.request_repaint();
    });
}

/// Scans `<root>/content/cars` off the UI thread.
pub fn scan(ctx: egui::Context, tx: Sender<Msg>, root: PathBuf) {
    std::thread::spawn(move || {
        let result = ac_scan::scan_cars(&root).map_err(|e| e.to_string());
        let _ = tx.send(Msg::Scanned { root, result });
        ctx.request_repaint();
    });
}

/// Opens a native folder dialog on a background thread.
pub fn pick_folder(ctx: egui::Context, tx: Sender<Msg>, target: PickTarget, start: Option<PathBuf>) {
    // Only one folder dialog may be open at a time, whichever Browse button opened it.
    if PICKER_OPEN.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(move || {
        let mut dialog = rfd::FileDialog::new();
        if let Some(dir) = start.filter(|p| p.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.pick_folder() {
            let _ = tx.send(Msg::Picked { target, path });
        }
        PICKER_OPEN.store(false, Ordering::Release);
        ctx.request_repaint();
    });
}

/// Copies every file of `cars` into `out_dir` off the UI thread.
pub fn extract(
    ctx: egui::Context,
    tx: Sender<Msg>,
    cars: Vec<Car>,
    out_dir: PathBuf,
    overwrite: bool,
    cancel: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let sink_tx = tx.clone();
        let sink_ctx = ctx.clone();
        let sink = move |event: &ProgressEvent<'_>| {
            let msg = match event {
                ProgressEvent::Started { files, .. } => Msg::ExtractStarted {
                    files: *files,
                },
                ProgressEvent::FileFinished { dest, status, .. } => Msg::FileDone {
                    name: dest
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    outcome: match status {
                        FileStatus::Copied { bytes } => FileOutcome::Copied(*bytes),
                        FileStatus::Skipped => FileOutcome::Skipped,
                        FileStatus::Failed(_) => FileOutcome::Failed,
                    },
                },
                _ => return,
            };
            let _ = sink_tx.send(msg);
            sink_ctx.request_repaint();
        };

        let opts = ExtractOptions { overwrite };
        let report = ac_extract::extract(&cars, &out_dir, &opts, &sink, &cancel);
        let _ = tx.send(Msg::ExtractFinished { report, out_dir });
        ctx.request_repaint();
    });
}
