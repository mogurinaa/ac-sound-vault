//! Pure Rust 7z: one solid LZMA2 block at preset 9 (64 MB dictionary, nice_len 273).

use crate::{PackError, PackProgress, Packer, Phase};
use sevenz_rust2::encoder_options::Lzma2Options;
use sevenz_rust2::{ArchiveEntry, ArchiveWriter, SourceReader};
use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub struct SevenZPacker;

impl Packer for SevenZPacker {
    fn name(&self) -> &'static str {
        "7z"
    }
    fn extension(&self) -> &'static str {
        "7z"
    }

    fn compress(
        &self,
        staging: &Path,
        out: &Path,
        total: u64,
        progress: &dyn PackProgress,
        cancel: &AtomicBool,
    ) -> Result<(), PackError> {
        let err = |e: &dyn std::fmt::Display| PackError::Packer(e.to_string());
        let mut paths: Vec<_> = std::fs::read_dir(staging)
            .map_err(|e| err(&e))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        paths.sort();

        let counter = Arc::new(AtomicU64::new(0));
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let mut lzma = Lzma2Options::from_level(9);
        lzma.set_nice_len(273);
        lzma.set_progress(counter.clone());
        lzma.set_cancellation(cancel_flag.clone());

        let mut writer = ArchiveWriter::create(out).map_err(|e| err(&e))?;
        writer.set_content_methods(vec![lzma.into()]);
        let mut entries = Vec::with_capacity(paths.len());
        let mut readers = Vec::with_capacity(paths.len());
        for p in &paths {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            entries.push(ArchiveEntry::from_path(p, name));
            readers.push(SourceReader::from(File::open(p).map_err(|e| err(&e))?));
        }

        let finished = AtomicBool::new(false);
        let result = std::thread::scope(|s| {
            // Watcher: forwards byte progress and the cancel flag to the encoder.
            s.spawn(|| {
                while !finished.load(Ordering::Relaxed) {
                    if cancel.load(Ordering::Relaxed) {
                        cancel_flag.store(true, Ordering::Relaxed);
                    }
                    progress.on_phase(&Phase::Compressing {
                        done: Some(counter.load(Ordering::Relaxed).min(total)),
                        total,
                    });
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
            let r = writer.push_archive_entries(entries, readers).map(|_| ());
            finished.store(true, Ordering::Relaxed);
            r
        });
        if cancel.load(Ordering::Relaxed) {
            return Ok(()); // caller deletes the partial file
        }
        result.map_err(|e| err(&e))?;
        writer.finish().map_err(|e| err(&e))?;
        Ok(())
    }
}
