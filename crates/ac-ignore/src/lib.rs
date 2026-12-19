//! Ignore list of stock Assetto Corsa cars.
//!
//! The baseline is a snapshot of car ids (embedded, or replaced by the user's
//! own `snapshot.txt` in the config dir). On top of that, `ignore_overrides.txt`
//! holds `+car` (force-ignore) and `-car` (force-show) lines. Matching is
//! case-insensitive.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

const EMBEDDED: &str = include_str!("../data/stock_cars.txt");
const SNAPSHOT_FILE: &str = "snapshot.txt";
const OVERRIDES_FILE: &str = "ignore_overrides.txt";

/// Config dir: `%APPDATA%\ac-sound-vault`, else `./ac-sound-vault` (non-Windows / no APPDATA).
pub fn config_dir() -> PathBuf {
    match std::env::var_os("APPDATA") {
        Some(p) if !p.is_empty() => PathBuf::from(p).join("ac-sound-vault"),
        _ => PathBuf::from("ac-sound-vault"),
    }
}

fn parse_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'))
}

#[derive(Debug, Clone)]
pub struct IgnoreList {
    dir: PathBuf,
    /// Baseline (lowercase ids).
    base: BTreeSet<String>,
    force_ignore: BTreeSet<String>,
    force_show: BTreeSet<String>,
}

impl IgnoreList {
    /// Loads from the default config dir.
    pub fn load() -> Self {
        Self::load_from(&config_dir())
    }

    /// Loads from `dir`; missing files are fine.
    pub fn load_from(dir: &Path) -> Self {
        let base_text = std::fs::read_to_string(dir.join(SNAPSHOT_FILE)).ok();
        let base = parse_lines(base_text.as_deref().unwrap_or(EMBEDDED))
            .map(str::to_lowercase)
            .collect();
        let mut list = Self {
            dir: dir.to_path_buf(),
            base,
            force_ignore: BTreeSet::new(),
            force_show: BTreeSet::new(),
        };
        if let Ok(text) = std::fs::read_to_string(dir.join(OVERRIDES_FILE)) {
            for line in parse_lines(&text) {
                if let Some(n) = line.strip_prefix('+') {
                    list.force_ignore.insert(n.trim().to_lowercase());
                } else if let Some(n) = line.strip_prefix('-') {
                    list.force_show.insert(n.trim().to_lowercase());
                }
            }
        }
        list
    }

    pub fn is_ignored(&self, name: &str) -> bool {
        let k = name.to_lowercase();
        if self.force_show.contains(&k) {
            false
        } else {
            self.force_ignore.contains(&k) || self.base.contains(&k)
        }
    }

    /// Ignores (`true`) or shows (`false`) a car, relative to the baseline.
    pub fn set_ignored(&mut self, name: &str, ignored: bool) {
        let k = name.trim().to_lowercase();
        self.force_ignore.remove(&k);
        self.force_show.remove(&k);
        let in_base = self.base.contains(&k);
        if ignored && !in_base {
            self.force_ignore.insert(k);
        } else if !ignored && in_base {
            self.force_show.insert(k);
        }
    }

    /// Replaces the baseline with `cars` and clears overrides (not saved until [`save`](Self::save)).
    pub fn snapshot_from(&mut self, cars: &[String]) {
        self.base = cars.iter().map(|c| c.trim().to_lowercase()).filter(|c| !c.is_empty()).collect();
        self.force_ignore.clear();
        self.force_show.clear();
    }

    /// Number of ids in the baseline.
    pub fn baseline_len(&self) -> usize {
        self.base.len()
    }

    /// Writes snapshot and overrides to the config dir (created if needed).
    pub fn save(&self) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let join = |set: &BTreeSet<String>| set.iter().map(|s| format!("{s}\n")).collect::<String>();
        std::fs::write(self.dir.join(SNAPSHOT_FILE), join(&self.base))?;
        let mut o = String::new();
        for n in &self.force_ignore {
            o.push_str(&format!("+{n}\n"));
        }
        for n in &self.force_show {
            o.push_str(&format!("-{n}\n"));
        }
        std::fs::write(self.dir.join(OVERRIDES_FILE), o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("ac_ignore_{}_{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn embedded_baseline_is_used_case_insensitively() {
        let d = tmp("emb");
        let l = IgnoreList::load_from(&d);
        assert!(l.baseline_len() > 100);
        assert!(l.is_ignored("Abarth500"));
        assert!(!l.is_ignored("my_modded_car"));
        assert!(!d.exists(), "load must not create files");
    }

    #[test]
    fn overrides_roundtrip() {
        let d = tmp("ovr");
        let mut l = IgnoreList::load_from(&d);
        l.set_ignored("my_mod", true);
        l.set_ignored("abarth500", false);
        l.save().unwrap();
        let l2 = IgnoreList::load_from(&d);
        assert!(l2.is_ignored("MY_MOD"));
        assert!(!l2.is_ignored("abarth500"));
        let mut l3 = l2.clone();
        l3.set_ignored("my_mod", false);
        l3.set_ignored("abarth500", true);
        l3.save().unwrap();
        let l4 = IgnoreList::load_from(&d);
        assert!(!l4.is_ignored("my_mod") && l4.is_ignored("abarth500"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn snapshot_replaces_baseline() {
        let d = tmp("snap");
        let mut l = IgnoreList::load_from(&d);
        l.set_ignored("x", true);
        l.snapshot_from(&["Car_A".into(), "car_b".into()]);
        assert!(l.is_ignored("car_a") && !l.is_ignored("abarth500") && !l.is_ignored("x"));
        l.save().unwrap();
        let l2 = IgnoreList::load_from(&d);
        assert!(l2.is_ignored("CAR_B") && !l2.is_ignored("abarth500"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
