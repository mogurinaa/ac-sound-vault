//! Common default Steam locations on every drive letter.

use crate::Locator;
use std::path::PathBuf;

/// Probes well-known Steam folder names on all drives (Windows), or the usual
/// per-user Steam folders elsewhere.
pub struct DefaultPathsLocator;

const DRIVE_SUFFIXES: [&str; 6] = [
    "SteamLibrary",
    "Steam",
    "Program Files (x86)\\Steam",
    "Program Files\\Steam",
    "Games\\Steam",
    "Games\\SteamLibrary",
];

impl Locator for DefaultPathsLocator {
    fn name(&self) -> &'static str {
        "default paths"
    }

    fn libraries(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        if cfg!(windows) {
            for letter in 'A'..='Z' {
                let drive = PathBuf::from(format!("{letter}:\\"));
                if !drive.exists() {
                    continue;
                }
                for suffix in DRIVE_SUFFIXES {
                    out.push(drive.join(suffix));
                }
            }
        } else if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            out.push(home.join(".steam").join("steam"));
            out.push(home.join(".local").join("share").join("Steam"));
        }
        out
    }
}
