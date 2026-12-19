//! Deep scan: walk the drives looking for an `assettocorsa` folder.
//! Slower than the Steam-based locators, used as a manual fallback.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{is_valid_ac_root, Detection};

const MAX_DEPTH: usize = 6;
const SKIP: &[&str] = &[
    "windows",
    "$recycle.bin",
    "system volume information",
    "programdata",
    "appdata",
    "node_modules",
    ".git",
    "target",
];

fn roots() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        (b'A'..=b'Z')
            .map(|c| PathBuf::from(format!("{}:\\", c as char)))
            .filter(|p| p.exists())
            .collect()
    }
    #[cfg(not(windows))]
    {
        vec![PathBuf::from("/")]
    }
}

/// Breadth-first search of all drives. Stops early when `cancel` is set.
pub fn deep_scan(cancel: &AtomicBool) -> Vec<Detection> {
    let mut found = Vec::new();
    for root in roots() {
        let mut queue = VecDeque::from([(root, 0usize)]);
        while let Some((dir, depth)) = queue.pop_front() {
            if cancel.load(Ordering::Relaxed) {
                return found;
            }
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                let path = entry.path();
                if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if name == "assettocorsa" && is_valid_ac_root(&path) {
                    found.push(Detection { root: path, source: "deep scan" });
                } else if depth < MAX_DEPTH && !SKIP.contains(&name.as_str()) {
                    queue.push_back((path, depth + 1));
                }
            }
        }
    }
    found
}
