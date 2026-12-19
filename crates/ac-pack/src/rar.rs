//! WinRAR's command line `Rar.exe`: max compression, solid, RAR5, files at archive root.

use crate::{PackError, PackProgress, Packer};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const EXE: &str = "Rar.exe";

fn is_file(p: &Path) -> Option<PathBuf> {
    p.is_file().then(|| p.to_path_buf())
}

/// Locates `Rar.exe`: explicit path (file, or a folder containing it), `PATH`,
/// then the standard WinRAR install folders. No registry access.
pub fn find_rar(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = explicit {
        if let Some(f) = is_file(p).or_else(|| is_file(&p.join(EXE))) {
            return Some(f);
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            if let Some(f) = is_file(&dir.join(EXE)) {
                return Some(f);
            }
        }
    }
    let mut roots: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|k| std::env::var_os(k).map(PathBuf::from))
        .collect();
    roots.push(PathBuf::from(r"C:\Program Files"));
    roots.push(PathBuf::from(r"C:\Program Files (x86)"));
    roots.into_iter().find_map(|r| is_file(&r.join("WinRAR").join(EXE)))
}

pub struct RarPacker {
    exe: PathBuf,
}

impl RarPacker {
    pub fn new(exe: PathBuf) -> Self {
        Self { exe }
    }
    pub fn exe(&self) -> &Path {
        &self.exe
    }
}

impl Packer for RarPacker {
    fn name(&self) -> &'static str {
        "RAR"
    }
    fn extension(&self) -> &'static str {
        "rar"
    }

    fn compress(
        &self,
        staging: &Path,
        out: &Path,
        _total: u64,
        _progress: &dyn PackProgress,
        cancel: &AtomicBool,
    ) -> Result<(), PackError> {
        // Archive name has a non-.rar suffix (".partial"); -ma5 + explicit name keeps it as-is.
        let mut cmd = Command::new(&self.exe);
        cmd.current_dir(staging)
            .args(["a", "-r-", "-m5", "-md64m", "-s", "-ma5", "-ep", "-y", "-idq"])
            .arg(out)
            .arg("*")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| PackError::Packer(format!("cannot start {}: {e}", self.exe.display())))?;
        loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(());
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    let mut err = String::new();
                    if let Some(mut s) = child.stderr.take() {
                        let _ = s.read_to_string(&mut err);
                    }
                    return if status.success() {
                        Ok(())
                    } else {
                        Err(PackError::Packer(format!("Rar.exe exited with {status}: {}", err.trim())))
                    };
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(e) => return Err(PackError::Packer(e.to_string())),
            }
        }
    }
}
