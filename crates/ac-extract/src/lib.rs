//! Copies car sfx files into ONE flat output folder. No decoding.
//!
//! Naming: a file is stored as `<car>__<file>` unless its name already starts
//! with the car name. Remaining collisions get `_2`, `_3`, ... before the
//! extension. Existing files in the output folder are never overwritten
//! unless [`ExtractOptions::overwrite`] is set; an existing file with the
//! same name and size is reported as skipped.

use ac_scan::{Car, SfxFile};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Default)]
pub struct ExtractOptions {
    /// Overwrite files that already exist in the output folder.
    pub overwrite: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileStatus {
    Copied { bytes: u64 },
    Skipped,
    Failed(String),
}

#[derive(Debug)]
pub enum ProgressEvent<'a> {
    Started { cars: usize, files: usize, bytes: u64 },
    CarStarted { car: &'a str, files: usize },
    FileFinished { car: &'a str, dest: &'a Path, status: &'a FileStatus },
    Finished { cancelled: bool },
}

/// Receives progress events. Closures `Fn(&ProgressEvent)` work too.
pub trait ProgressSink: Send + Sync {
    fn on_event(&self, event: &ProgressEvent<'_>);
}

impl<F> ProgressSink for F
where
    F: Fn(&ProgressEvent<'_>) + Send + Sync,
{
    fn on_event(&self, event: &ProgressEvent<'_>) {
        self(event)
    }
}

/// Sink that ignores everything.
pub struct NullSink;

impl ProgressSink for NullSink {
    fn on_event(&self, _event: &ProgressEvent<'_>) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub source: PathBuf,
    pub error: String,
}

#[derive(Debug, Default)]
pub struct Report {
    /// Destination paths written.
    pub copied: Vec<PathBuf>,
    /// Destination paths that already existed (not overwritten).
    pub skipped: Vec<PathBuf>,
    pub failed: Vec<Failure>,
    pub bytes_copied: u64,
    pub cancelled: bool,
}

/// Base file name for a car file, before collision handling.
pub fn flat_name(car: &str, file: &SfxFile) -> String {
    let base = file
        .relative
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    if base.to_lowercase().starts_with(&car.to_lowercase()) {
        base
    } else {
        format!("{car}__{base}")
    }
}

fn with_suffix(name: &str, n: u32) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 => format!("{}_{}{}", &name[..i], n, &name[i..]),
        _ => format!("{name}_{n}"),
    }
}

enum Plan {
    Write(PathBuf),
    Skip(PathBuf),
}

fn plan_dest(out_dir: &Path, name: &str, size: u64, used: &mut HashSet<String>, overwrite: bool) -> Plan {
    let mut n = 1u32;
    loop {
        let candidate = if n == 1 { name.to_string() } else { with_suffix(name, n) };
        n += 1;
        let key = candidate.to_lowercase();
        if used.contains(&key) {
            continue;
        }
        let path = out_dir.join(&candidate);
        match std::fs::metadata(&path) {
            Ok(meta) if !overwrite => {
                used.insert(key);
                if meta.is_file() && meta.len() == size {
                    return Plan::Skip(path);
                }
                continue;
            }
            _ => {
                used.insert(key);
                return Plan::Write(path);
            }
        }
    }
}

/// Copies all files of `cars` into `out_dir` (created if missing).
pub fn extract(
    cars: &[Car],
    out_dir: &Path,
    opts: &ExtractOptions,
    sink: &dyn ProgressSink,
    cancel: &AtomicBool,
) -> Report {
    let mut report = Report::default();
    sink.on_event(&ProgressEvent::Started {
        cars: cars.len(),
        files: cars.iter().map(|c| c.files.len()).sum(),
        bytes: cars.iter().map(Car::total_size).sum(),
    });

    if let Err(e) = std::fs::create_dir_all(out_dir) {
        report.failed.push(Failure {
            source: out_dir.to_path_buf(),
            error: e.to_string(),
        });
        sink.on_event(&ProgressEvent::Finished { cancelled: false });
        return report;
    }

    let mut used: HashSet<String> = HashSet::new();
    'cars: for car in cars {
        sink.on_event(&ProgressEvent::CarStarted {
            car: &car.name,
            files: car.files.len(),
        });
        for file in &car.files {
            if cancel.load(Ordering::Relaxed) {
                report.cancelled = true;
                break 'cars;
            }
            let name = flat_name(&car.name, file);
            let (dest, status) = match plan_dest(out_dir, &name, file.size, &mut used, opts.overwrite) {
                Plan::Skip(dest) => {
                    report.skipped.push(dest.clone());
                    (dest, FileStatus::Skipped)
                }
                Plan::Write(dest) => match std::fs::copy(&file.path, &dest) {
                    Ok(bytes) => {
                        report.copied.push(dest.clone());
                        report.bytes_copied += bytes;
                        (dest, FileStatus::Copied { bytes })
                    }
                    Err(e) => {
                        report.failed.push(Failure {
                            source: file.path.clone(),
                            error: e.to_string(),
                        });
                        (dest, FileStatus::Failed(e.to_string()))
                    }
                },
            };
            sink.on_event(&ProgressEvent::FileFinished {
                car: &car.name,
                dest: &dest,
                status: &status,
            });
        }
    }
    sink.on_event(&ProgressEvent::Finished {
        cancelled: report.cancelled,
    });
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Mutex;

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let p = std::env::temp_dir().join(format!("ac_extract_{}_{}", std::process::id(), n));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            TempDir(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Builds a fake AC tree and scans it.
    fn fake_cars(t: &TempDir) -> Vec<Car> {
        let cars = t.0.join("ac").join("content").join("cars");
        for (car, files) in [
            ("car_a", vec![("car_a.bank", "AAAA"), ("GUIDs.txt", "guid-a")]),
            ("car_b", vec![("GUIDs.txt", "guid-bb"), ("engine.fsb", "E")]),
        ] {
            let sfx = cars.join(car).join("sfx");
            fs::create_dir_all(&sfx).unwrap();
            for (n, c) in files {
                fs::write(sfx.join(n), c).unwrap();
            }
        }
        ac_scan::scan_cars(&t.0.join("ac")).unwrap()
    }

    #[test]
    fn flat_naming_rules() {
        let f = |rel: &str| SfxFile {
            path: PathBuf::from(rel),
            relative: PathBuf::from(rel),
            size: 0,
        };
        assert_eq!(flat_name("car_a", &f("car_a.bank")), "car_a.bank");
        assert_eq!(flat_name("car_a", &f("GUIDs.txt")), "car_a__GUIDs.txt");
        assert_eq!(flat_name("car_a", &f("sub/x.bin")), "car_a__x.bin");
        assert_eq!(with_suffix("a.txt", 2), "a_2.txt");
        assert_eq!(with_suffix("noext", 3), "noext_3");
    }

    #[test]
    fn copies_everything_into_one_flat_folder() {
        let t = TempDir::new();
        let cars = fake_cars(&t);
        let out = t.0.join("out");
        let events = Mutex::new(0usize);
        let sink = |_: &ProgressEvent<'_>| *events.lock().unwrap() += 1;
        let r = extract(&cars, &out, &ExtractOptions::default(), &sink, &AtomicBool::new(false));

        assert_eq!(r.copied.len(), 4);
        assert!(r.failed.is_empty() && r.skipped.is_empty());
        let mut names: Vec<_> = fs::read_dir(&out)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["car_a.bank", "car_a__GUIDs.txt", "car_b__GUIDs.txt", "car_b__engine.fsb"]
        );
        assert_eq!(fs::read_to_string(out.join("car_b__GUIDs.txt")).unwrap(), "guid-bb");
        assert_eq!(r.bytes_copied, 4 + 6 + 7 + 1);
        assert!(*events.lock().unwrap() >= 6);
    }

    #[test]
    fn name_collisions_get_numeric_suffix() {
        let t = TempDir::new();
        let src = t.0.join("src");
        fs::create_dir_all(&src).unwrap();
        // Two files in different subfolders flatten to the same name.
        fs::create_dir_all(src.join("x")).unwrap();
        fs::create_dir_all(src.join("y")).unwrap();
        fs::write(src.join("x").join("s.bin"), "1").unwrap();
        fs::write(src.join("y").join("s.bin"), "22").unwrap();
        let car = Car {
            name: "c".into(),
            sfx_dir: src.clone(),
            files: vec![
                SfxFile { path: src.join("x").join("s.bin"), relative: PathBuf::from("x/s.bin"), size: 1 },
                SfxFile { path: src.join("y").join("s.bin"), relative: PathBuf::from("y/s.bin"), size: 2 },
            ],
        };
        let out = t.0.join("out");
        let r = extract(&[car], &out, &ExtractOptions::default(), &NullSink, &AtomicBool::new(false));
        assert_eq!(r.copied.len(), 2);
        assert_eq!(fs::read_to_string(out.join("c__s.bin")).unwrap(), "1");
        assert_eq!(fs::read_to_string(out.join("c__s_2.bin")).unwrap(), "22");
    }

    #[test]
    fn never_overwrites_unless_asked() {
        let t = TempDir::new();
        let cars = fake_cars(&t);
        let out = t.0.join("out");
        fs::create_dir_all(&out).unwrap();
        // Same name, different size: must be preserved, new copy gets _2.
        fs::write(out.join("car_a.bank"), "different-size").unwrap();
        let r = extract(&cars[..1], &out, &ExtractOptions::default(), &NullSink, &AtomicBool::new(false));
        assert_eq!(fs::read_to_string(out.join("car_a.bank")).unwrap(), "different-size");
        assert_eq!(fs::read_to_string(out.join("car_a_2.bank")).unwrap(), "AAAA");
        assert_eq!(r.copied.len(), 2);

        // Second run: identical files already exist -> skipped.
        let r2 = extract(&cars[..1], &out, &ExtractOptions::default(), &NullSink, &AtomicBool::new(false));
        assert_eq!(r2.skipped.len(), 2);
        assert!(r2.copied.is_empty());

        // Overwrite mode replaces the original name.
        let r3 = extract(&cars[..1], &out, &ExtractOptions { overwrite: true }, &NullSink, &AtomicBool::new(false));
        assert_eq!(r3.copied.len(), 2);
        assert_eq!(fs::read_to_string(out.join("car_a.bank")).unwrap(), "AAAA");
    }

    #[test]
    fn cancellation_stops_early() {
        let t = TempDir::new();
        let cars = fake_cars(&t);
        let out = t.0.join("out");
        let r = extract(&cars, &out, &ExtractOptions::default(), &NullSink, &AtomicBool::new(true));
        assert!(r.cancelled);
        assert!(r.copied.is_empty());
    }

    #[test]
    fn missing_source_is_reported_as_failure() {
        let t = TempDir::new();
        let car = Car {
            name: "c".into(),
            sfx_dir: t.0.clone(),
            files: vec![SfxFile { path: t.0.join("gone.bin"), relative: PathBuf::from("gone.bin"), size: 1 }],
        };
        let r = extract(&[car], &t.0.join("out"), &ExtractOptions::default(), &NullSink, &AtomicBool::new(false));
        assert_eq!(r.failed.len(), 1);
    }
}
