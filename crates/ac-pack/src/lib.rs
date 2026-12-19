//! Packs the sfx files of selected cars into ONE archive (RAR via WinRAR's
//! `Rar.exe`, or pure-Rust 7z). Files are first staged flat into a temp dir
//! (using `ac_extract`'s naming), compressed, and the staging dir is always
//! removed again.

mod rar;
mod sevenz;

pub use rar::{find_rar, RarPacker};
pub use sevenz::SevenZPacker;

use ac_extract::{ExtractOptions, ProgressEvent};
use ac_scan::Car;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Auto,
    Rar,
    SevenZ,
}

impl Format {
    /// Format implied by a file extension (`rar` / `7z`), else `Auto`.
    pub fn from_path(path: &Path) -> Format {
        match path.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref() {
            Some("rar") => Format::Rar,
            Some("7z") => Format::SevenZ,
            _ => Format::Auto,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// Copying file `done` of `total` into the staging dir.
    Staging { done: usize, total: usize },
    /// Compressing. `done`/`total` are uncompressed bytes when the packer can tell.
    Compressing { done: Option<u64>, total: u64 },
    Done,
}

/// Receives phases. Closures `Fn(&Phase)` work too.
pub trait PackProgress: Send + Sync {
    fn on_phase(&self, phase: &Phase);
}

impl<F: Fn(&Phase) + Send + Sync> PackProgress for F {
    fn on_phase(&self, phase: &Phase) {
        self(phase)
    }
}

pub struct NullProgress;
impl PackProgress for NullProgress {
    fn on_phase(&self, _: &Phase) {}
}

#[derive(Debug)]
pub enum PackError {
    /// Output archive exists and overwrite is off.
    Exists(PathBuf),
    NothingToPack,
    Io(String),
    Packer(String),
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackError::Exists(p) => write!(f, "{} already exists (overwrite is off)", p.display()),
            PackError::NothingToPack => write!(f, "no files to pack"),
            PackError::Io(e) => write!(f, "{e}"),
            PackError::Packer(e) => write!(f, "compression failed: {e}"),
        }
    }
}

impl std::error::Error for PackError {}

/// Compresses the flat contents of a staging dir into one archive.
pub trait Packer: Send + Sync {
    fn name(&self) -> &'static str;
    /// File extension without dot, e.g. `rar`.
    fn extension(&self) -> &'static str;
    /// Compresses every file in `staging` (archive root, no folders) into `out`.
    /// `total_bytes` is the uncompressed size. Must stop and fail when `cancel` is set.
    fn compress(
        &self,
        staging: &Path,
        out: &Path,
        total_bytes: u64,
        progress: &dyn PackProgress,
        cancel: &AtomicBool,
    ) -> Result<(), PackError>;
}

/// Rar when `Rar.exe` is found (and not forced to 7z), else the built-in 7z.
/// `Format::Rar` without a Rar.exe also falls back to 7z; check [`find_rar`] to tell the user.
pub fn pick_packer(pref: Format, rar_path: Option<&Path>) -> Box<dyn Packer> {
    if pref != Format::SevenZ {
        if let Some(exe) = find_rar(rar_path) {
            return Box::new(RarPacker::new(exe));
        }
    }
    Box::new(SevenZPacker)
}

#[derive(Debug, Clone, Default)]
pub struct PackOptions {
    pub overwrite: bool,
}

#[derive(Debug, Default)]
pub struct PackReport {
    pub archive: PathBuf,
    pub packer: &'static str,
    pub files: usize,
    pub original_bytes: u64,
    pub archive_bytes: u64,
    /// Files that could not be staged: (source, error).
    pub failed: Vec<(PathBuf, String)>,
    pub cancelled: bool,
}

impl PackReport {
    /// Fraction saved, 0.0..=1.0.
    pub fn saved_ratio(&self) -> f64 {
        if self.original_bytes == 0 {
            0.0
        } else {
            (1.0 - self.archive_bytes as f64 / self.original_bytes as f64).max(0.0)
        }
    }
}

struct Staging(PathBuf);
impl Staging {
    fn new() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Staging(std::env::temp_dir().join(format!("ac-sound-vault-stage-{}-{nanos}", std::process::id())))
    }
}
impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Stages `cars`, compresses them into `out` (extension forced to the packer's) and cleans up.
/// A cancelled run returns `Ok` with `cancelled = true` and leaves no archive.
pub fn pack(
    cars: &[Car],
    out: &Path,
    packer: &dyn Packer,
    opts: &PackOptions,
    progress: &dyn PackProgress,
    cancel: &AtomicBool,
) -> Result<PackReport, PackError> {
    let ext_ok = out
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(packer.extension()));
    let out = if ext_ok { out.to_path_buf() } else { out.with_extension(packer.extension()) };
    let out = std::path::absolute(&out).unwrap_or(out);
    if out.exists() && !opts.overwrite {
        return Err(PackError::Exists(out));
    }
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).map_err(|e| PackError::Io(format!("{}: {e}", parent.display())))?;
    }

    let staging = Staging::new();
    let total_files: usize = cars.iter().map(|c| c.files.len()).sum();
    let counter = std::sync::atomic::AtomicUsize::new(0);
    let sink = |ev: &ProgressEvent<'_>| {
        if let ProgressEvent::FileFinished { .. } = ev {
            let n = counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            progress.on_phase(&Phase::Staging { done: n, total: total_files });
        }
    };
    let rep = ac_extract::extract(cars, &staging.0, &ExtractOptions { overwrite: true }, &sink, cancel);

    let mut report = PackReport {
        archive: out.clone(),
        packer: packer.name(),
        files: rep.copied.len(),
        original_bytes: rep.bytes_copied,
        failed: rep.failed.iter().map(|f| (f.source.clone(), f.error.clone())).collect(),
        ..Default::default()
    };
    if rep.cancelled {
        report.cancelled = true;
        return Ok(report);
    }
    if rep.copied.is_empty() {
        return Err(PackError::NothingToPack);
    }

    let partial = {
        let mut n = out.clone().into_os_string();
        n.push(".partial");
        PathBuf::from(n)
    };
    let _ = std::fs::remove_file(&partial);
    progress.on_phase(&Phase::Compressing { done: None, total: report.original_bytes });
    let result = packer.compress(&staging.0, &partial, report.original_bytes, progress, cancel);
    let result = match result {
        Ok(()) if cancel.load(std::sync::atomic::Ordering::Relaxed) => {
            report.cancelled = true;
            Ok(())
        }
        Ok(()) => std::fs::rename(&partial, &out).map_err(|e| PackError::Io(format!("{}: {e}", out.display()))),
        Err(e) => Err(e),
    };
    if result.is_err() || report.cancelled {
        let _ = std::fs::remove_file(&partial);
    }
    // A cancel that surfaced as a packer error is still a cancel.
    if result.is_err() && cancel.load(std::sync::atomic::Ordering::Relaxed) {
        report.cancelled = true;
        return Ok(report);
    }
    result?;
    if !report.cancelled {
        report.archive_bytes = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
        progress.on_phase(&Phase::Done);
    }
    Ok(report)
}

#[cfg(test)]
mod tests;
