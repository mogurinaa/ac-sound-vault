mod args;

use ac_extract::{extract, ExtractOptions, FileStatus, ProgressEvent};
use ac_scan::Car;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

fn human(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("error: {msg}");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args = match args::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}\n\n{}", args::USAGE);
            return ExitCode::from(2);
        }
    };
    if args.help {
        print!("{}", args::USAGE);
        return ExitCode::SUCCESS;
    }

    let root = match &args.ac_path {
        Some(p) => match ac_locator::resolve_user_path(p) {
            Some(r) => r,
            None => {
                return fail(&format!(
                    "{} is not an Assetto Corsa folder (content/cars not found)",
                    p.display()
                ))
            }
        },
        None => match ac_locator::detect() {
            Some(r) => r,
            None => {
                return fail("Assetto Corsa not found automatically; pass --ac-path <dir>");
            }
        },
    };
    println!("Assetto Corsa: {}", root.display());

    let all_cars = match ac_scan::scan_cars(&root) {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string()),
    };
    let ignore = ac_ignore::IgnoreList::load();
    let ignored = all_cars.iter().filter(|c| ignore.is_ignored(&c.name)).count();
    // --car may name an ignored car explicitly only with --include-ignored.
    let cars: Vec<Car> = if args.include_ignored {
        all_cars
    } else {
        all_cars.into_iter().filter(|c| !ignore.is_ignored(&c.name)).collect()
    };
    if !args.include_ignored && ignored > 0 {
        println!("{ignored} stock/ignored cars hidden (use --include-ignored to show them)");
    }

    if args.list {
        for c in &cars {
            println!("{:<40} {:>4} files {:>10}", c.name, c.files.len(), human(c.total_size()));
        }
        let files: usize = cars.iter().map(|c| c.files.len()).sum();
        let bytes: u64 = cars.iter().map(Car::total_size).sum();
        println!("{} modded cars with sfx, {} files, {}", cars.len(), files, human(bytes));
        return ExitCode::SUCCESS;
    }

    let selected: Vec<Car> = if args.all {
        cars
    } else if !args.cars.is_empty() {
        let mut sel = Vec::new();
        for want in &args.cars {
            match cars.iter().find(|c| c.name.eq_ignore_ascii_case(want)) {
                Some(c) => {
                    if !sel.iter().any(|s: &Car| s.name == c.name) {
                        sel.push(c.clone());
                    }
                }
                None => return fail(&format!("car not found or has no sfx: {want}")),
            }
        }
        sel
    } else {
        return fail("nothing selected: pass --all or --car <name> (or --list)");
    };

    if let Some(archive) = &args.pack {
        return run_pack(&selected, archive, &args);
    }

    let out = args.out.unwrap_or_else(|| PathBuf::from("ac_sounds"));
    let sink = |ev: &ProgressEvent<'_>| match ev {
        ProgressEvent::Started { cars, files, bytes } => {
            println!("Copying {files} files ({}) from {cars} cars...", human(*bytes))
        }
        ProgressEvent::CarStarted { car, files } => println!("  {car} ({files} files)"),
        ProgressEvent::FileFinished { dest, status: FileStatus::Failed(e), .. } => {
            eprintln!("  failed {}: {e}", dest.display())
        }
        _ => {}
    };
    let cancel = AtomicBool::new(false);
    let opts = ExtractOptions { overwrite: args.overwrite };
    let report = extract(&selected, &out, &opts, &sink, &cancel);

    println!(
        "Done: {} copied ({}), {} skipped, {} failed -> {}",
        report.copied.len(),
        human(report.bytes_copied),
        report.skipped.len(),
        report.failed.len(),
        out.display()
    );
    if report.failed.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn run_pack(selected: &[Car], archive: &std::path::Path, args: &args::Args) -> ExitCode {
    use ac_pack::{Format, PackOptions, Phase};
    let format = match (args.format, Format::from_path(archive)) {
        (Some(f), _) if f != Format::Auto => f,
        (_, f) => f,
    };
    let packer = ac_pack::pick_packer(format, args.rar_path.as_deref());
    if format == Format::Rar && packer.extension() != "rar" {
        eprintln!("warning: Rar.exe not found, using built-in 7z instead (pass --rar-path)");
    }
    println!("Packing {} cars with {}...", selected.len(), packer.name());
    let last = std::sync::Mutex::new(String::new());
    let sink = |p: &Phase| {
        let line = match p {
            Phase::Staging { done, total } if done == total => format!("Staged {total} files"),
            Phase::Compressing { .. } => "Compressing...".to_string(),
            _ => return,
        };
        let mut l = last.lock().unwrap();
        if *l != line {
            println!("  {line}");
            *l = line;
        }
    };
    let cancel = AtomicBool::new(false);
    match ac_pack::pack(selected, archive, packer.as_ref(), &PackOptions { overwrite: args.overwrite }, &sink, &cancel) {
        Ok(r) => {
            for (src, e) in &r.failed {
                eprintln!("  failed {}: {e}", src.display());
            }
            println!(
                "Done: {} files, {} -> {} ({:.1}% saved, {}) -> {}",
                r.files,
                human(r.original_bytes),
                human(r.archive_bytes),
                r.saved_ratio() * 100.0,
                r.packer,
                r.archive.display()
            );
            if r.failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(1) }
        }
        Err(e) => fail(&e.to_string()),
    }
}
