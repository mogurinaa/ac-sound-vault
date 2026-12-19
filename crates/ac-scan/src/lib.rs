//! List Assetto Corsa cars and the files in their `sfx` folders.

use std::fmt;
use std::path::{Path, PathBuf};

/// One file inside a car's `sfx` folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxFile {
    /// Path to the file.
    pub path: PathBuf,
    /// Path relative to the car's `sfx` folder.
    pub relative: PathBuf,
    pub size: u64,
}

/// A car that has an `sfx` folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Car {
    /// Folder name under `content/cars`.
    pub name: String,
    pub sfx_dir: PathBuf,
    pub files: Vec<SfxFile>,
}

impl Car {
    pub fn total_size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

#[derive(Debug)]
pub enum ScanError {
    /// `<root>/content/cars` does not exist.
    NotAcRoot(PathBuf),
    Io { path: PathBuf, source: std::io::Error },
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScanError::NotAcRoot(p) => {
                write!(f, "not an Assetto Corsa folder (no content/cars): {}", p.display())
            }
            ScanError::Io { path, source } => write!(f, "{}: {}", path.display(), source),
        }
    }
}

impl std::error::Error for ScanError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ScanError::Io { source, .. } => Some(source),
            ScanError::NotAcRoot(_) => None,
        }
    }
}

/// Scans `<ac_root>/content/cars`, returning cars that have an `sfx` folder,
/// sorted by name. Cars whose `sfx` folder cannot be read are skipped.
pub fn scan_cars(ac_root: &Path) -> Result<Vec<Car>, ScanError> {
    let cars_dir = ac_root.join("content").join("cars");
    if !cars_dir.is_dir() {
        return Err(ScanError::NotAcRoot(ac_root.to_path_buf()));
    }
    let entries = std::fs::read_dir(&cars_dir).map_err(|source| ScanError::Io {
        path: cars_dir.clone(),
        source,
    })?;

    let mut cars = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(car) = scan_car(&name, &dir) {
            cars.push(car);
        }
    }
    cars.sort_by_key(|c| c.name.to_lowercase());
    Ok(cars)
}

/// Scans a single car folder; `None` if it has no readable `sfx` folder.
pub fn scan_car(name: &str, car_dir: &Path) -> Option<Car> {
    let sfx_dir = car_dir.join("sfx");
    if !sfx_dir.is_dir() {
        return None;
    }
    let mut files = Vec::new();
    collect_files(&sfx_dir, &sfx_dir, &mut files).ok()?;
    files.sort_by(|a, b| a.relative.cmp(&b.relative));
    Some(Car {
        name: name.to_string(),
        sfx_dir,
        files,
    })
}

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<SfxFile>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let meta = entry.metadata()?;
        if meta.is_dir() {
            collect_files(base, &path, out)?;
        } else if meta.is_file() {
            let relative = path.strip_prefix(base).unwrap_or(&path).to_path_buf();
            out.push(SfxFile {
                path,
                relative,
                size: meta.len(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let p = std::env::temp_dir().join(format!("ac_scan_{}_{}", std::process::id(), n));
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

    #[test]
    fn scans_cars_and_skips_those_without_sfx() {
        let t = TempDir::new();
        let cars = t.0.join("content").join("cars");
        let a = cars.join("zeta_car").join("sfx");
        let b = cars.join("Alpha_car").join("sfx").join("sub");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::create_dir_all(cars.join("no_sfx").join("data")).unwrap();
        fs::write(cars.join("stray_file.txt"), "x").unwrap();
        fs::write(a.join("zeta_car.bank"), vec![0u8; 10]).unwrap();
        fs::write(a.join("GUIDs.txt"), vec![0u8; 3]).unwrap();
        fs::write(b.join("deep.bin"), vec![0u8; 7]).unwrap();

        let found = scan_cars(&t.0).unwrap();
        let names: Vec<_> = found.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Alpha_car", "zeta_car"]);

        let zeta = &found[1];
        assert_eq!(zeta.files.len(), 2);
        assert_eq!(zeta.total_size(), 13);
        assert_eq!(zeta.files[0].relative, PathBuf::from("GUIDs.txt"));
        assert_eq!(zeta.files[1].size, 10);

        let alpha = &found[0];
        assert_eq!(alpha.files[0].relative, Path::new("sub").join("deep.bin"));
    }

    #[test]
    fn rejects_non_ac_root() {
        let t = TempDir::new();
        assert!(matches!(scan_cars(&t.0), Err(ScanError::NotAcRoot(_))));
    }
}
