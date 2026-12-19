//! Application state, message handling and the frame layout.
//! Background work lives in `worker`; panels only read state and call the
//! methods below.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use ac_ignore::IgnoreList;
use ac_pack::{Format, PackReport, Phase};
use ac_scan::Car;
use eframe::egui;

use crate::panels;
use crate::theme;
use crate::worker::{self, Located, Msg, PickTarget};

/// Where the Assetto Corsa install stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Locate {
    Searching,
    Ready(Located),
    Missing,
}

/// Live state of a running pack.
pub struct RunProgress {
    pub phase: Phase,
    pub cancelling: bool,
    cancel: Arc<AtomicBool>,
}

/// Summary shown in the result card once a pack ends.
pub struct RunResult {
    pub archive: PathBuf,
    pub packer: &'static str,
    pub files: usize,
    pub original_bytes: u64,
    pub archive_bytes: u64,
    pub saved: f64,
    pub failed: usize,
    pub cancelled: bool,
    /// Set when packing failed outright.
    pub error: Option<String>,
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
    /// Archive file path.
    pub(crate) out_path: String,
    pub(crate) format: Format,
    /// `Rar.exe` found on this PC, if any.
    pub(crate) rar: Option<PathBuf>,
    pub(crate) overwrite: bool,
    pub(crate) ignore: IgnoreList,
    pub(crate) show_ignored: bool,
    /// The snapshot confirmation row is open.
    pub(crate) confirm_snapshot: bool,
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
            out_path: default_out_path(),
            format: Format::Auto,
            rar: ac_pack::find_rar(None),
            overwrite: false,
            ignore: IgnoreList::load(),
            show_ignored: false,
            confirm_snapshot: false,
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
        match target {
            PickTarget::AcRoot => worker::pick_folder(
                ctx.clone(),
                self.tx.clone(),
                target,
                self.ac_root().map(PathBuf::from),
            ),
            PickTarget::Output => {
                worker::pick_save(ctx.clone(), self.tx.clone(), PathBuf::from(self.out_path.trim()))
            }
        }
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

    pub fn can_pack(&self) -> bool {
        !self.selected.is_empty() && !self.is_running() && !self.out_path.trim().is_empty()
    }

    pub fn is_ignored(&self, name: &str) -> bool {
        self.ignore.is_ignored(name)
    }

    /// Cars that are on the ignore list.
    pub fn ignored_count(&self) -> usize {
        self.cars.iter().filter(|c| self.is_ignored(&c.name)).count()
    }

    /// Cars that are not ignored.
    pub fn modded_count(&self) -> usize {
        self.cars.len() - self.ignored_count()
    }

    /// Cars currently ticked, in list order. Ignored cars are never included.
    pub fn selected_cars(&self) -> Vec<&Car> {
        self.cars
            .iter()
            .filter(|c| self.selected.contains(&c.name) && !self.is_ignored(&c.name))
            .collect()
    }

    /// (file count, total bytes) across the selected cars.
    pub fn selection_totals(&self) -> (usize, u64) {
        self.selected_cars()
            .iter()
            .fold((0, 0), |(f, b), c| (f + c.files.len(), b + c.total_size()))
    }

    /// Indices of cars that match the search box and the ignored filter.
    pub fn visible(&self) -> Vec<usize> {
        self.cars
            .iter()
            .enumerate()
            .filter(|(_, c)| (self.show_ignored || !self.is_ignored(&c.name)) && matches_query(&self.search, &c.name))
            .map(|(i, _)| i)
            .collect()
    }

    /// The format that will actually be used.
    pub fn effective_format(&self) -> Format {
        match (self.format, &self.rar) {
            (Format::SevenZ, _) | (_, None) => Format::SevenZ,
            _ => Format::Rar,
        }
    }

    pub fn set_format(&mut self, format: Format) {
        self.format = format;
        let ext = if self.effective_format() == Format::Rar { "rar" } else { "7z" };
        let path = PathBuf::from(self.out_path.trim());
        if Format::from_path(&path) != Format::Auto {
            self.out_path = path.with_extension(ext).display().to_string();
        }
    }

    /// Ignores or un-ignores a car and persists the choice.
    pub fn set_ignored(&mut self, name: &str, ignored: bool) {
        self.ignore.set_ignored(name, ignored);
        if ignored {
            self.selected.remove(name);
        }
        if let Err(e) = self.ignore.save() {
            self.notice = Some(format!("Could not save the ignore list: {e}"));
        }
    }

    /// Saves every scanned car as the new stock baseline.
    pub fn snapshot_installed(&mut self) {
        let names: Vec<String> = self.cars.iter().map(|c| c.name.clone()).collect();
        self.ignore.snapshot_from(&names);
        self.selected.clear();
        self.confirm_snapshot = false;
        if let Err(e) = self.ignore.save() {
            self.notice = Some(format!("Could not save the ignore list: {e}"));
        }
    }

    pub fn toggle(&mut self, name: &str) {
        if self.is_ignored(name) {
            return;
        }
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
            if self.is_ignored(&name) {
                continue;
            }
            if on {
                self.selected.insert(name);
            } else {
                self.selected.remove(&name);
            }
        }
    }

    pub fn start_pack(&mut self, ctx: &egui::Context) {
        if !self.can_pack() {
            return;
        }
        let cars: Vec<Car> = self.selected_cars().into_iter().cloned().collect();
        let cancel = Arc::new(AtomicBool::new(false));
        self.result = None;
        self.notice = None;
        self.run = Some(RunProgress {
            phase: Phase::Staging { done: 0, total: cars.iter().map(|c| c.files.len()).sum() },
            cancelling: false,
            cancel: Arc::clone(&cancel),
        });
        worker::pack(
            ctx.clone(),
            self.tx.clone(),
            cars,
            PathBuf::from(self.out_path.trim()),
            self.format,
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
                } => self.out_path = path.display().to_string(),
                Msg::PackPhase(phase) => {
                    if let Some(run) = &mut self.run {
                        run.phase = phase;
                    }
                }
                Msg::PackFinished(result) => {
                    self.run = None;
                    self.result = Some(match result {
                        Ok(report) => RunResult::from_report(&report),
                        Err(e) => RunResult::error(e),
                    });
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
            || self.can_pack();
        if animating {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }
}

impl RunResult {
    fn from_report(r: &PackReport) -> Self {
        Self {
            archive: r.archive.clone(),
            packer: r.packer,
            files: r.files,
            original_bytes: r.original_bytes,
            archive_bytes: r.archive_bytes,
            saved: r.saved_ratio(),
            failed: r.failed.len(),
            cancelled: r.cancelled,
            error: None,
        }
    }

    fn error(message: String) -> Self {
        Self {
            archive: PathBuf::new(),
            packer: "",
            files: 0,
            original_bytes: 0,
            archive_bytes: 0,
            saved: 0.0,
            failed: 0,
            cancelled: false,
            error: Some(message),
        }
    }
}

/// Case-insensitive substring match; an empty query matches everything.
pub fn matches_query(query: &str, name: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || name.to_lowercase().contains(&q)
}

/// `%USERPROFILE%\Documents\ac_modded_sounds.rar` (or the home folder, or the working folder).
fn default_out_path() -> String {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let base = home
        .map(|h| {
            let docs = h.join("Documents");
            if docs.is_dir() { docs } else { h }
        })
        .unwrap_or_default();
    base.join("ac_modded_sounds.rar").display().to_string()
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
