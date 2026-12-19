//! Tiny std-only argument parser.

use std::fmt;
use ac_pack::Format;
use std::path::PathBuf;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// Archive to create (`.rar` / `.7z`).
    pub pack: Option<PathBuf>,
    pub format: Option<Format>,
    pub rar_path: Option<PathBuf>,
    pub include_ignored: bool,
    pub ac_path: Option<PathBuf>,
    pub out: Option<PathBuf>,
    pub cars: Vec<String>,
    pub all: bool,
    pub list: bool,
    pub overwrite: bool,
    pub help: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ArgError {
    MissingValue(String),
    Unknown(String),
    BadValue(String, String),
}

impl fmt::Display for ArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArgError::MissingValue(o) => write!(f, "option {o} needs a value"),
            ArgError::Unknown(o) => write!(f, "unknown argument: {o}"),
            ArgError::BadValue(o, v) => write!(f, "bad value for {o}: {v}"),
        }
    }
}

impl std::error::Error for ArgError {}

pub const USAGE: &str = "\
ac-extract - copy all Assetto Corsa car sfx files into one folder

USAGE:
    ac-extract [--ac-path <dir>] --list
    ac-extract [--ac-path <dir>] --out <dir> (--all | --car <name>...) [--overwrite]
    ac-extract [--ac-path <dir>] --pack <archive> (--all | --car <name>...) [--format rar|7z|auto]
               [--rar-path <Rar.exe>] [--include-ignored] [--overwrite]

OPTIONS:
    --ac-path <dir>   Assetto Corsa folder (or Steam library). Autodetected if omitted
    --out <dir>       Output folder, all files are copied flat into it (default: ac_sounds)
    --car <name>      Car to extract (repeatable, case-insensitive)
    --all             Extract every car
    --pack <file>     Compress into ONE archive instead (e.g. ac_sounds.rar); extension picks rar/7z
    --format <f>      rar, 7z or auto (auto = RAR when WinRAR is found, else built-in 7z)
    --rar-path <p>    Path to Rar.exe (or WinRAR folder) if not autodetected
    --include-ignored Also include stock cars (skipped by default in --list, --all and --pack)
    --list            List cars with sfx files and exit
    --overwrite       Overwrite files that already exist in the output folder
    -h, --help        Show this help
";

pub fn parse<I: IntoIterator<Item = String>>(items: I) -> Result<Args, ArgError> {
    let mut args = Args::default();
    let mut it = items.into_iter();
    while let Some(arg) = it.next() {
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
            _ => (arg.clone(), None),
        };
        let value =|it: &mut dyn Iterator<Item = String>| {
            inline
                .clone()
                .or_else(|| it.next())
                .ok_or_else(|| ArgError::MissingValue(name.clone()))
        };
        match name.as_str() {
            "--ac-path" => args.ac_path = Some(PathBuf::from(value(&mut it)?)),
            "--out" => args.out = Some(PathBuf::from(value(&mut it)?)),
            "--car" => args.cars.push(value(&mut it)?),
            "--pack" => args.pack = Some(PathBuf::from(value(&mut it)?)),
            "--format" => {
                let v = value(&mut it)?;
                args.format = Some(match v.to_lowercase().as_str() {
                    "rar" => Format::Rar,
                    "7z" => Format::SevenZ,
                    "auto" => Format::Auto,
                    _ => return Err(ArgError::BadValue(name.clone(), v)),
                });
            }
            "--rar-path" => args.rar_path = Some(PathBuf::from(value(&mut it)?)),
            "--include-ignored" => args.include_ignored = true,
            "--all" => args.all = true,
            "--list" => args.list = true,
            "--overwrite" => args.overwrite = true,
            "-h" | "--help" => args.help = true,
            _ => return Err(ArgError::Unknown(arg)),
        }
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Result<Args, ArgError> {
        parse(s.split_whitespace().map(String::from))
    }

    #[test]
    fn parses_all_options() {
        let a = p("--ac-path D:/ac --out o --car a --car=b --all --list --overwrite --pack x.7z --format 7z --rar-path r --include-ignored").unwrap();
        assert_eq!(a.pack, Some(PathBuf::from("x.7z")));
        assert_eq!(a.format, Some(Format::SevenZ));
        assert!(a.include_ignored && a.rar_path.is_some());
        assert_eq!(a.ac_path, Some(PathBuf::from("D:/ac")));
        assert_eq!(a.out, Some(PathBuf::from("o")));
        assert_eq!(a.cars, ["a", "b"]);
        assert!(a.all && a.list && a.overwrite && !a.help);
    }

    #[test]
    fn errors() {
        assert_eq!(p("--out"), Err(ArgError::MissingValue("--out".into())));
        assert!(matches!(p("--format zip"), Err(ArgError::BadValue(..))));
        assert_eq!(p("--nope"), Err(ArgError::Unknown("--nope".into())));
        assert!(p("-h").unwrap().help);
    }
}
