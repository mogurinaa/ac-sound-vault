//! Background tasks. Each task runs on its own std thread and reports back
//! through an mpsc channel, then wakes the UI with `request_repaint`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use ac_pack::{Format, PackOptions, PackReport, Phase};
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
    PackPhase(Phase),
    PackFinished(Result<PackReport, String>),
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
    // Only one dialog may be open at a time, whichever Browse button opened it.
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

/// Opens a native save-file dialog for the archive (.rar / .7z).
pub fn pick_save(ctx: egui::Context, tx: Sender<Msg>, current: PathBuf) {
    if PICKER_OPEN.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(move || {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Archive", &["rar", "7z"])
            .set_file_name(
                current
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "ac_modded_sounds.rar".into()),
            );
        if let Some(dir) = current.parent().filter(|p| p.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.save_file() {
            let _ = tx.send(Msg::Picked { target: PickTarget::Output, path });
        }
        PICKER_OPEN.store(false, Ordering::Release);
        ctx.request_repaint();
    });
}

/// Stages `cars` and compresses them into one archive off the UI thread.
pub fn pack(
    ctx: egui::Context,
    tx: Sender<Msg>,
    cars: Vec<Car>,
    out: PathBuf,
    format: Format,
    overwrite: bool,
    cancel: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let sink_tx = tx.clone();
        let sink_ctx = ctx.clone();
        let sink = move |phase: &Phase| {
            let _ = sink_tx.send(Msg::PackPhase(phase.clone()));
            sink_ctx.request_repaint();
        };
        let packer = ac_pack::pick_packer(format, None);
        let result = ac_pack::pack(&cars, &out, packer.as_ref(), &PackOptions { overwrite }, &sink, &cancel)
            .map_err(|e| e.to_string());
        let _ = tx.send(Msg::PackFinished(result));
        ctx.request_repaint();
    });
}
