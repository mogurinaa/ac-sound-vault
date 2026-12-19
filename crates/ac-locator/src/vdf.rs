//! Minimal parser for Steam's `libraryfolders.vdf`.

use crate::Locator;
use std::path::PathBuf;

#[derive(Debug, PartialEq)]
enum Tok {
    Str(String),
    Open,
    Close,
}

fn tokenize(text: &str) -> Vec<Tok> {
    let mut toks = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let mut buf = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.peek() {
                            Some('\\') | Some('"') => buf.push(chars.next().unwrap()),
                            _ => buf.push('\\'),
                        },
                        _ => buf.push(c),
                    }
                }
                toks.push(Tok::Str(buf));
            }
            '{' => toks.push(Tok::Open),
            '}' => toks.push(Tok::Close),
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    toks
}

/// Extracts library paths from `libraryfolders.vdf` text.
///
/// Handles both the modern format (`"0" { "path" "D:\\Lib" ... }`) and the
/// legacy one (`"1" "D:\\Lib"`). Result is de-duplicated, order preserved.
pub fn parse_library_paths(text: &str) -> Vec<PathBuf> {
    let toks = tokenize(text);
    let mut out: Vec<PathBuf> = Vec::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < toks.len() {
        match &toks[i] {
            Tok::Open => depth += 1,
            Tok::Close => depth = depth.saturating_sub(1),
            Tok::Str(key) => {
                if let Some(Tok::Str(value)) = toks.get(i + 1) {
                    let modern = key.eq_ignore_ascii_case("path") && depth >= 2;
                    let legacy =
                        depth == 1 && !key.is_empty() && key.chars().all(|c| c.is_ascii_digit());
                    if (modern || legacy) && !value.is_empty() {
                        let p = PathBuf::from(value);
                        if !out.contains(&p) {
                            out.push(p);
                        }
                    }
                    i += 1; // consume the value token
                }
            }
        }
        i += 1;
    }
    out
}

/// Reads `<base>/steamapps/libraryfolders.vdf` for each base Steam folder.
pub struct VdfLocator {
    bases: Vec<PathBuf>,
}

impl VdfLocator {
    pub fn new(bases: Vec<PathBuf>) -> Self {
        Self { bases }
    }
}

impl Locator for VdfLocator {
    fn name(&self) -> &'static str {
        "libraryfolders.vdf"
    }

    fn libraries(&self) -> Vec<PathBuf> {
        let mut libs = Vec::new();
        for base in &self.bases {
            let file = base.join("steamapps").join("libraryfolders.vdf");
            if let Ok(text) = std::fs::read_to_string(file) {
                for p in parse_library_paths(&text) {
                    if !libs.contains(&p) {
                        libs.push(p);
                    }
                }
            }
        }
        libs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modern_format() {
        let text = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"228980"		"123456"
			"244210"		"999"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
		"apps"
		{
			"244210"		"5"
		}
	}
}
"#;
        assert_eq!(
            parse_library_paths(text),
            vec![
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                PathBuf::from(r"D:\SteamLibrary"),
            ]
        );
    }

    #[test]
    fn legacy_format_and_comments() {
        let text = r#"
"LibraryFolders"
{
	"TimeNextStatsReport"		"1234567"
	"ContentStatsID"		"-99"
	// a comment "5" "bogus"
	"1"		"E:\\Games\\Steam"
	"2"		"F:\\SteamLibrary"
}
"#;
        assert_eq!(
            parse_library_paths(text),
            vec![
                PathBuf::from(r"E:\Games\Steam"),
                PathBuf::from(r"F:\SteamLibrary"),
            ]
        );
    }

    #[test]
    fn empty_and_garbage() {
        assert!(parse_library_paths("").is_empty());
        assert!(parse_library_paths("\"unterminated").is_empty());
    }
}
