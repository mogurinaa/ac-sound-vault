//! Application state, message handling and the frame layout.
//! Background work lives in `worker`; panels only read state and call the
//! methods below.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use ac_extract::Report;
use ac_scan::Car;
use eframe::egui;

use crate::panels;
use crate::theme;
use crate::worker::{self, FileOutcome, Located, Msg, PickTarget};

/// Where the Assetto Corsa install stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Locate {
    Searching,
    Ready(Located),
    Missing,
}

/// Live state of a running extraction.
pub struct RunProgress {
    pub files_total: usize,
    pub files_done: usize,
    pub copied: usize,
    pub skipped: usize,
    pub failed: usize,
    pub bytes_copied: u64,
    pub current: String,
    pub cancelling: bool,
    cancel: Arc<AtomicBool>,
}

/// Summary shown in the result card once an extraction ends.
pub struct RunResult {
    pub copied: usize,
    pub skipped: usize,
    pub failed: usize,
    pub bytes_copied: u64,
    pub cancelled: bool,
    pub out_dir: PathBuf,
}

pub struct App {
    pub(crate) now: f64,
    pub(crate) locate: Locate,
    pub(crate) cars: Vec<Car>,
    pub(crate) scanning: bool,
    pub(crate) deep_scanning: bool,
    pub(crate) scan_error: Option<String>,
    pub(crate) notice: Option<String>,
    pub(crate) search: String,
    pub(crate) selected: BTreeSet<String>,
    pub(crate) focus: Option<String>,
    pub(crate) focus_changed_at: f64,
    pub(crate) loaded_at: f64,
    pub(crate) out_dir: String,
    pub(crate) overwrite: bool,
    /// `Some` while the AC path text field is open.
    pub(crate) path_edit: Option<String>,
    pub(crate) run: Option<RunProgress>,
    pub(crate) result: Option<RunResult>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            now: 0.0,
            locate: Locate::Searching,
            cars: Vec::new(),
            scanning: false,
            deep_scanning: false,
            scan_error: None,
            notice: None,
            search: String::new(),
            selected: BTreeSet::new(),
            focus: None,
            focus_changed_at: 0.0,
            loaded_at: 0.0,
            out_dir: default_out_dir(),
            overwrite: false,
            path_edit: None,
            run: None,
            result: None,
            tx,
            rx,
        };
        app.start_detect(ctx);
        app
    }

    pub fn start_detect(&mut self, ctx: &egui::Context) {
        self.begin_detect(ctx, false);
    }

    /// Slow fallback: walks every drive looking for an assettocorsa folder.
    pub fn start_deep_scan(&mut self, ctx: &egui::Context) {
        self.begin_detect(ctx, true);
    }

    fn begin_detect(&mut self, ctx: &egui::Context, deep: bool) {
        self.deep_scanning = deep;
        self.locate = Locate::Searching;
        self.cars.clear();
        self.selected.clear();
        self.focus = None;
        self.scan_error = None;
        worker::detect(ctx.clone(), self.tx.clone(), deep);
    }

    fn start_scan(&mut self, ctx: &egui::Context, root: PathBuf) {
        self.scanning = true;
        self.scan_error = None;
        worker::scan(ctx.clone(), self.tx.clone(), root);
    }

    /// Validates a user typed or picked path and scans it when it is an AC install.
    pub fn apply_manual_path(&mut self, ctx: &egui::Context, path: PathBuf) {
        match ac_locator::resolve_user_path(&path) {
            Some(root) => {
                self.notice = None;
                self.path_edit = None;
                self.locate = Locate::Ready(Located {
                    root: root.clone(),
                    source: "manual",
                });
                self.start_scan(ctx, root);
            }
            None => {
                self.notice = Some(format!(
                    "No content\\cars folder found in {}",
                    path.display()
                ));
            }
        }
    }

    pub fn request_pick(&self, ctx: &egui::Context, target: PickTarget) {
        let start = match target {
            PickTarget::AcRoot => self.ac_root().map(PathBuf::from),
            PickTarget::Output => Some(PathBuf::from(self.out_dir.trim())),
        };
        worker::pick_folder(ctx.clone(), self.tx.clone(), target, start);
    }

    pub fn ac_root(&self) -> Option<&str> {
        match &self.locate {
            Locate::Ready(l) => l.root.to_str(),
            _ => None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }

    pub fn can_extract(&self) -> bool {
        !self.selected.is_empty() && !self.is_running() && !self.out_dir.trim().is_empty()
    }

    /// Cars currently ticked, in list order.
    pub fn selected_cars(&self) -> Vec<&Car> {
        self.cars
            .iter()
            .filter(|c| self.selected.contains(&c.name))
            .collect()
    }

    /// (file count, total bytes) across the selected cars.
    pub fn selection_totals(&self) -> (usize, u64) {
        self.selected_cars()
            .iter()
            .fold((0, 0), |(f, b), c| (f + c.files.len(), b + c.total_size()))
    }

    /// Indices of cars that match the search box.
    pub fn visible(&self) -> Vec<usize> {
        self.cars
            .iter()
            .enumerate()
            .filter(|(_, c)| matches_query(&self.search, &c.name))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn toggle(&mut self, name: &str) {
        if !self.selected.remove(name) {
            self.selected.insert(name.to_string());
        }
    }

    pub fn set_focus(&mut self, name: &str) {
        if self.focus.as_deref() != Some(name) {
            self.focus = Some(name.to_string());
            self.focus_changed_at = self.now;
        }
    }

    /// Ticks or clears every car that is currently visible in the search.
    pub fn set_visible_selected(&mut self, on: bool) {
        for i in self.visible() {
            let name = self.cars[i].name.clone();
            if on {
                self.selected.insert(name);
            } else {
                self.selected.remove(&name);
            }
        }
    }

    pub fn start_extract(&mut self, ctx: &egui::Context) {
        if !self.can_extract() {
            return;
        }
        let cars: Vec<Car> = self.selected_cars().into_iter().cloned().collect();
        let files_total = cars.iter().map(|c| c.files.len()).sum();
        let cancel = Arc::new(AtomicBool::new(false));
        self.result = None;
        self.notice = None;
        self.run = Some(RunProgress {
            files_total,
            files_done: 0,
            copied: 0,
            skipped: 0,
            failed: 0,
            bytes_copied: 0,
            current: String::new(),
            cancelling: false,
            cancel: Arc::clone(&cancel),
        });
        worker::extract(
            ctx.clone(),
            self.tx.clone(),
            cars,
            PathBuf::from(self.out_dir.trim()),
            self.overwrite,
            cancel,
        );
    }

    pub fn cancel_run(&mut self) {
        if let Some(run) = &mut self.run {
            run.cancel.store(true, Ordering::Relaxed);
            run.cancelling = true;
        }
    }

    fn drain(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Detected(Some(found)) => {
                    self.deep_scanning = false;
                    let root = found.root.clone();
                    self.locate = Locate::Ready(found);
                    self.start_scan(ctx, root);
                }
                Msg::Detected(None) => {
                    self.deep_scanning = false;
                    self.locate = Locate::Missing;
                }
                Msg::Scanned { root, result } => {
                    let current = matches!(&self.locate, Locate::Ready(l) if l.root == root);
                    if !current {
                        continue;
                    }
                    self.scanning = false;
                    match result {
                        Ok(cars) => self.set_cars(cars),
                        Err(e) => {
                            self.cars.clear();
                            self.scan_error = Some(e);
                        }
                    }
                }
                Msg::Picked {
                    target: PickTarget::AcRoot,
                    path,
                } => self.apply_manual_path(ctx, path),
                Msg::Picked {
                    target: PickTarget::Output,
                    path,
                } => self.out_dir = path.display().to_string(),
                Msg::ExtractStarted { files } => {
                    if let Some(run) = &mut self.run {
                        run.files_total = files;
                    }
                }
                Msg::FileDone { name, outcome } => {
                    if let Some(run) = &mut self.run {
                        run.files_done += 1;
                        run.current = name;
                        match outcome {
                            FileOutcome::Copied(bytes) => {
                                run.copied += 1;
                                run.bytes_copied += bytes;
                            }
                            FileOutcome::Skipped => run.skipped += 1,
                            FileOutcome::Failed => run.failed += 1,
                        }
                    }
                }
                Msg::ExtractFinished { report, out_dir } => {
                    self.run = None;
                    self.result = Some(RunResult::from_report(&report, out_dir));
                }
            }
        }
    }

    fn set_cars(&mut self, cars: Vec<Car>) {
        self.selected.retain(|n| cars.iter().any(|c| &c.name == n));
        let keep_focus = self
            .focus
            .as_ref()
            .is_some_and(|f| cars.iter().any(|c| &c.name == f));
        if !keep_focus {
            self.focus = cars.first().map(|c| c.name.clone());
            self.focus_changed_at = self.now;
        }
        self.cars = cars;
        self.loaded_at = self.now;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.now = ctx.input(|i| i.time);
        self.drain(&ctx);

        egui::Panel::top("top_bar")
            .frame(theme::panel_frame())
            .show(ui, |ui| panels::top_bar::show(self, ui));
        egui::Panel::bottom("bottom_bar")
            .frame(theme::panel_frame())
            .show(ui, |ui| panels::bottom_bar::show(self, ui));
        egui::Panel::left("car_list")
            .resizable(true)
            .default_size(440.0)
            .size_range(360.0..=560.0)
            .frame(theme::panel_frame())
            .show(ui, |ui| panels::car_list::show(self, ui));
        egui::CentralPanel::default()
            .frame(theme::panel_frame())
            .show(ui, |ui| panels::details::show(self, ui));

        let animating = self.scanning
            || self.is_running()
            || matches!(self.locate, Locate::Searching)
            || self.can_extract();
        if animating {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }
}

impl RunResult {
    fn from_report(report: &Report, out_dir: PathBuf) -> Self {
        Self {
            copied: report.copied.len(),
            skipped: report.skipped.len(),
            failed: report.failed.len(),
            bytes_copied: report.bytes_copied,
            cancelled: report.cancelled,
            out_dir,
        }
    }
}

/// Case-insensitive substring match; an empty query matches everything.
pub fn matches_query(query: &str, name: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || name.to_lowercase().contains(&q)
}

/// `%USERPROFILE%\Desktop\AC Sound Vault`, falling back to the working folder.
fn default_out_dir() -> String {
    std::env::var_os("USERPROFILE")
        .map(|home| PathBuf::from(home).join("Desktop").join("AC Sound Vault"))
        .unwrap_or_else(|| PathBuf::from("AC Sound Vault"))
        .display()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::matches_query;

    #[test]
    fn search_is_case_insensitive_substring() {
        assert!(matches_query("", "anything"));
        assert!(matches_query("  ", "anything"));
        assert!(matches_query("AMG", "mercedes_amg_gt3"));
        assert!(!matches_query("ferrari", "mercedes_amg_gt3"));
    }
}
