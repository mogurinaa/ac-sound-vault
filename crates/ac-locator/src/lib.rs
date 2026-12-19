//! Autodetect the Assetto Corsa install folder.
//!
//! Each detection strategy implements [`Locator`] and yields candidate Steam
//! library roots (folders that contain `steamapps`). [`detect_all`] runs the
//! built-in strategies and keeps only roots where
//! `<lib>/steamapps/common/assettocorsa/content/cars` exists.

mod deep;
mod defaults;
mod registry;
mod vdf;

use std::path::{Path, PathBuf};

pub use deep::deep_scan;
pub use defaults::DefaultPathsLocator;
pub use registry::{parse_reg_query_output, RegistryLocator};
pub use vdf::{parse_library_paths, VdfLocator};

/// A detection strategy producing candidate Steam library roots.
pub trait Locator {
    /// Short human readable name, used as [`Detection::source`].
    fn name(&self) -> &'static str;
    /// Candidate Steam library roots (folders that contain `steamapps`).
    /// Candidates need not exist or contain Assetto Corsa.
    fn libraries(&self) -> Vec<PathBuf>;
}

/// A validated Assetto Corsa installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    /// The `assettocorsa` folder.
    pub root: PathBuf,
    /// Name of the [`Locator`] that found it first.
    pub source: &'static str,
}

/// `<library>/steamapps/common/assettocorsa`.
pub fn ac_root_in_library(library: &Path) -> PathBuf {
    library
        .join("steamapps")
        .join("common")
        .join("assettocorsa")
}

/// A folder is a valid AC root if `content/cars` exists inside it.
pub fn is_valid_ac_root(root: &Path) -> bool {
    root.join("content").join("cars").is_dir()
}

/// Accepts a user supplied path that is either the AC root itself or a Steam
/// library root, and returns the valid AC root if any.
pub fn resolve_user_path(path: &Path) -> Option<PathBuf> {
    if is_valid_ac_root(path) {
        return Some(path.to_path_buf());
    }
    let nested = ac_root_in_library(path);
    is_valid_ac_root(&nested).then_some(nested)
}

fn dedup_key(p: &Path) -> String {
    p.to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_lowercase()
}

/// Runs the given locators in order and returns all distinct valid installs.
pub fn detect_all_with(locators: &[&dyn Locator]) -> Vec<Detection> {
    let mut seen = Vec::new();
    let mut found = Vec::new();
    for loc in locators {
        for lib in loc.libraries() {
            let root = ac_root_in_library(&lib);
            if !is_valid_ac_root(&root) {
                continue;
            }
            let key = dedup_key(&root);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            found.push(Detection {
                root,
                source: loc.name(),
            });
        }
    }
    found
}

/// Runs the built-in strategies: registry, `libraryfolders.vdf`, default paths.
pub fn detect_all() -> Vec<Detection> {
    let registry = RegistryLocator;
    let defaults = DefaultPathsLocator;

    let mut bases: Vec<PathBuf> = registry.libraries();
    bases.extend(defaults.libraries());
    bases.retain(|p| p.is_dir());
    let vdf = VdfLocator::new(bases);

    detect_all_with(&[&registry, &vdf, &defaults])
}

/// First valid Assetto Corsa root found by the built-in strategies.
pub fn detect() -> Option<PathBuf> {
    detect_all().into_iter().next().map(|d| d.root)
}

#[cfg(test)]
pub(crate) mod testutil {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    /// Temp directory removed on drop.
    pub struct TempDir(pub PathBuf);

    impl TempDir {
        pub fn new(tag: &str) -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let p = std::env::temp_dir().join(format!(
                "ac_locator_{}_{}_{}",
                tag,
                std::process::id(),
                n
            ));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            TempDir(p)
        }
        pub fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::TempDir;
    use super::*;
    use std::fs;

    fn make_library(lib: &Path) -> PathBuf {
        let root = ac_root_in_library(lib);
        fs::create_dir_all(root.join("content").join("cars")).unwrap();
        root
    }

    struct Fixed(&'static str, Vec<PathBuf>);
    impl Locator for Fixed {
        fn name(&self) -> &'static str {
            self.0
        }
        fn libraries(&self) -> Vec<PathBuf> {
            self.1.clone()
        }
    }

    #[test]
    fn validity_check() {
        let t = TempDir::new("valid");
        assert!(!is_valid_ac_root(t.path()));
        fs::create_dir_all(t.path().join("content")).unwrap();
        assert!(!is_valid_ac_root(t.path()));
        fs::create_dir_all(t.path().join("content").join("cars")).unwrap();
        assert!(is_valid_ac_root(t.path()));
    }

    #[test]
    fn resolve_user_path_accepts_root_or_library() {
        let t = TempDir::new("resolve");
        let lib = t.path().join("lib");
        let root = make_library(&lib);
        assert_eq!(resolve_user_path(&root), Some(root.clone()));
        assert_eq!(resolve_user_path(&lib), Some(root));
        assert_eq!(resolve_user_path(&t.path().join("nope")), None);
    }

    #[test]
    fn detect_all_with_filters_and_dedups() {
        let t = TempDir::new("detect");
        let good = t.path().join("good");
        let root = make_library(&good);
        let bad = t.path().join("bad");
        fs::create_dir_all(&bad).unwrap();

        let a = Fixed("a", vec![bad.clone(), good.clone()]);
        let b = Fixed("b", vec![good.clone()]);
        let found = detect_all_with(&[&a, &b]);
        assert_eq!(
            found,
            vec![Detection {
                root,
                source: "a"
            }]
        );
    }

    #[test]
    fn vdf_locator_finds_extra_library() {
        let t = TempDir::new("vdfloc");
        let steam = t.path().join("steam");
        let extra = t.path().join("extra");
        make_library(&extra);
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        let escaped = extra.to_string_lossy().replace('\\', "\\\\");
        let text = format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{escaped}\"\n\t}}\n}}\n"
        );
        fs::write(steam.join("steamapps").join("libraryfolders.vdf"), text).unwrap();

        let loc = VdfLocator::new(vec![steam]);
        let found = detect_all_with(&[&loc]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].root, ac_root_in_library(&extra));
    }
}

#[cfg(test)]
mod deep_tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn cancelled_scan_returns_nothing() {
        let cancel = AtomicBool::new(true);
        assert!(deep_scan(&cancel).is_empty());
    }
}
