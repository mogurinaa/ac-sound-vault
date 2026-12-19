use super::*;
use std::fs;
use std::process::Command;
use std::sync::atomic::AtomicUsize;

static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn serial() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

static N: AtomicUsize = AtomicUsize::new(0);

struct Tmp(PathBuf);
impl Tmp {
    fn new() -> Self {
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("ac_pack_test_{}_{n}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fake_cars(t: &Tmp) -> Vec<Car> {
    let root = t.0.join("ac");
    for (car, files) in [("car_a", ["car_a.bank", "GUIDs.txt"]), ("car_b", ["engine.fsb", "GUIDs.txt"])] {
        let sfx = root.join("content").join("cars").join(car).join("sfx");
        fs::create_dir_all(&sfx).unwrap();
        for (i, f) in files.iter().enumerate() {
            fs::write(sfx.join(f), format!("{car}-{f}-").repeat(2000 * (i + 1))).unwrap();
        }
    }
    ac_scan::scan_cars(&root).unwrap()
}

fn staging_dirs() -> usize {
    let prefix = format!("ac-sound-vault-stage-{}-", std::process::id());
    fs::read_dir(std::env::temp_dir())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(&prefix))
        .count()
}

fn expected(cars: &[Car]) -> Vec<(String, Vec<u8>)> {
    let mut v = Vec::new();
    for c in cars {
        for f in &c.files {
            v.push((ac_extract::flat_name(&c.name, f), fs::read(&f.path).unwrap()));
        }
    }
    v.sort();
    v
}

fn dir_contents(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().into_owned(), fs::read(e.path()).unwrap()))
        .collect();
    v.sort();
    v
}

#[test]
fn sevenz_roundtrip_and_cleanup() {
    let _g = serial();
    let t = Tmp::new();
    let cars = fake_cars(&t);
    let out = t.0.join("o").join("x.7z");
    let events = std::sync::Mutex::new(Vec::new());
    let sink = |p: &Phase| events.lock().unwrap().push(p.clone());
    let r = pack(&cars, &out, &SevenZPacker, &PackOptions::default(), &sink, &AtomicBool::new(false)).unwrap();
    assert_eq!(r.files, 4);
    assert!(r.archive_bytes > 0 && r.archive_bytes < r.original_bytes);
    assert!(!out.with_extension("7z.partial").exists());
    assert_eq!(staging_dirs(), 0);
    let ev = events.lock().unwrap();
    assert!(ev.contains(&Phase::Staging { done: 4, total: 4 }) && ev.last() == Some(&Phase::Done));

    let dest = t.0.join("dec");
    sevenz_rust2::decompress_file(&out, &dest).unwrap();
    assert_eq!(dir_contents(&dest), expected(&cars));
}

#[test]
fn refuses_existing_archive_unless_overwrite() {
    let _g = serial();
    let t = Tmp::new();
    let cars = fake_cars(&t);
    let out = t.0.join("x.7z");
    fs::write(&out, "old").unwrap();
    let c = AtomicBool::new(false);
    let e = pack(&cars, &out, &SevenZPacker, &PackOptions::default(), &NullProgress, &c);
    assert!(matches!(e, Err(PackError::Exists(_))));
    assert_eq!(fs::read_to_string(&out).unwrap(), "old");
    pack(&cars, &out, &SevenZPacker, &PackOptions { overwrite: true }, &NullProgress, &c).unwrap();
    assert!(fs::metadata(&out).unwrap().len() > 3);
}

#[test]
fn extension_is_forced_and_cancel_leaves_nothing() {
    let _g = serial();
    let t = Tmp::new();
    let cars = fake_cars(&t);
    let r = pack(&cars, &t.0.join("a.rar"), &SevenZPacker, &PackOptions::default(), &NullProgress, &AtomicBool::new(false)).unwrap();
    assert_eq!(r.archive, t.0.join("a.7z"));
    let out = t.0.join("c.7z");
    let r = pack(&cars, &out, &SevenZPacker, &PackOptions::default(), &NullProgress, &AtomicBool::new(true)).unwrap();
    assert!(r.cancelled && !out.exists());
    assert_eq!(staging_dirs(), 0);
}

#[test]
fn rar_roundtrip_when_installed() {
    let _g = serial();
    let Some(exe) = find_rar(None) else {
        eprintln!("Rar.exe not found, skipping");
        return;
    };
    let t = Tmp::new();
    let cars = fake_cars(&t);
    let out = t.0.join("x.rar");
    let packer = RarPacker::new(exe.clone());
    let r = pack(&cars, &out, &packer, &PackOptions::default(), &NullProgress, &AtomicBool::new(false)).unwrap();
    assert!(r.archive_bytes > 0 && r.archive_bytes < r.original_bytes);
    assert_eq!(staging_dirs(), 0);

    let ok = Command::new(&exe).arg("t").arg("-idq").arg(&out).status().unwrap();
    assert!(ok.success());
    // Names are at the archive root (bare listing has no path separators).
    let lb = Command::new(&exe).arg("lb").arg(&out).output().unwrap();
    let names = String::from_utf8_lossy(&lb.stdout).to_string();
    assert_eq!(names.lines().filter(|l| !l.trim().is_empty()).count(), 4);
    assert!(!names.contains('\\') && !names.contains('/'), "{names}");

    let dest = t.0.join("dec");
    fs::create_dir_all(&dest).unwrap();
    let mut dest_arg = dest.clone().into_os_string();
    dest_arg.push("\\");
    let x = Command::new(&exe).args(["x", "-idq", "-y"]).arg(&out).arg(dest_arg).status().unwrap();
    assert!(x.success());
    assert_eq!(dir_contents(&dest), expected(&cars));
}

#[test]
fn rar_cancel_kills_and_cleans() {
    let _g = serial();
    let Some(exe) = find_rar(None) else { return };
    let t = Tmp::new();
    let cars = fake_cars(&t);
    let out = t.0.join("c.rar");
    let r = pack(&cars, &out, &RarPacker::new(exe), &PackOptions::default(), &NullProgress, &AtomicBool::new(true)).unwrap();
    assert!(r.cancelled && !out.exists());
}
