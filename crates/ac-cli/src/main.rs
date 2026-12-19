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

    let cars = match ac_scan::scan_cars(&root) {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string()),
    };

    if args.list {
        for c in &cars {
            println!("{:<40} {:>4} files {:>10}", c.name, c.files.len(), human(c.total_size()));
        }
        let files: usize = cars.iter().map(|c| c.files.len()).sum();
        let bytes: u64 = cars.iter().map(Car::total_size).sum();
        println!("{} cars with sfx, {} files, {}", cars.len(), files, human(bytes));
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
