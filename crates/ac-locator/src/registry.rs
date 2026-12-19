//! Steam install path from the Windows registry via `reg query` (no crates).

use crate::Locator;
use std::path::PathBuf;

/// Parses the output of `reg query <key> /v <value>` and returns the REG_SZ data.
pub fn parse_reg_query_output(output: &str, value_name: &str) -> Option<PathBuf> {
    for line in output.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix(value_name) {
            if let Some(data) = rest.trim_start().strip_prefix("REG_SZ") {
                let data = data.trim();
                if !data.is_empty() {
                    return Some(PathBuf::from(data));
                }
            }
        }
    }
    None
}

#[cfg(windows)]
fn reg_query(key: &str, value: &str) -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("reg")
        .args(["query", key, "/v", value])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(not(windows))]
fn reg_query(_key: &str, _value: &str) -> Option<String> {
    None
}

/// Reads the Steam folder from `HKCU\Software\Valve\Steam` and
/// `HKLM\SOFTWARE\WOW6432Node\Valve\Steam`. Yields nothing off Windows.
pub struct RegistryLocator;

impl Locator for RegistryLocator {
    fn name(&self) -> &'static str {
        "registry"
    }

    fn libraries(&self) -> Vec<PathBuf> {
        let queries = [
            (r"HKCU\Software\Valve\Steam", "SteamPath"),
            (r"HKLM\SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
        ];
        let mut out: Vec<PathBuf> = Vec::new();
        for (key, value) in queries {
            if let Some(text) = reg_query(key, value) {
                if let Some(p) = parse_reg_query_output(&text, value) {
                    if !out.contains(&p) {
                        out.push(p);
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_reg_output() {
        let text = "\r\nHKEY_CURRENT_USER\\Software\\Valve\\Steam\r\n    SteamPath    REG_SZ    c:/program files (x86)/steam\r\n\r\n";
        assert_eq!(
            parse_reg_query_output(text, "SteamPath"),
            Some(PathBuf::from("c:/program files (x86)/steam"))
        );
        assert_eq!(parse_reg_query_output(text, "InstallPath"), None);
        assert_eq!(parse_reg_query_output("", "SteamPath"), None);
    }
}
