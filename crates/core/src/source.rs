//! "Show me the file": open a settings file in the user's editor. Only files this app
//! manages (and the built-in theme files it reads) can be opened, never a caller-given path.

use crate::paths::cmd;
use crate::{themes, Error, Paths, Result};
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// `shell` is shell.json; `theme:<name>` is a theme's colors.toml.
pub fn resolve(paths: &Paths, key: &str) -> Result<PathBuf> {
    if key == "menu" {
        return Ok(paths.menu_extension());
    }
    if key == "shell" {
        return Ok(paths.shell_json());
    }
    if let Some(name) = key.strip_prefix("theme:") {
        if !themes::valid_name(name) {
            return Err(Error::Invalid(format!("invalid theme name {name:?}")));
        }
        for dir in [paths.user_themes_dir(), paths.builtin_themes_dir()] {
            let f = dir.join(name).join("colors.toml");
            if f.is_file() {
                return Ok(f);
            }
        }
        return Err(Error::Invalid(format!("unknown theme {name}")));
    }
    if let Some(name) = key.strip_prefix("hypr:") {
        if HYPR_FILES.contains(&name) {
            return Ok(paths.hypr_dir().join(format!("{name}.lua")));
        }
    }
    Err(Error::Invalid(format!("unknown source {key:?}")))
}

/// Hand-written Hyprland files the app shows read-only (it never parses or edits them).
pub const HYPR_FILES: [&str; 5] = ["input", "looknfeel", "bindings", "monitors", "autostart"];

pub fn read_hypr(paths: &Paths, name: &str) -> Result<String> {
    let path = resolve(paths, &format!("hypr:{name}"))?;
    match std::fs::read_to_string(&path) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(Error::io(&path, e)),
    }
}

/// Line of `needle` in the file (1-based), for editors that accept a line. Best effort.
pub fn find_line(text: &str, needle: &str) -> Option<usize> {
    text.lines().position(|l| l.contains(needle)).map(|i| i + 1)
}

pub fn open(paths: &Paths, key: &str) -> Result<PathBuf> {
    let path = resolve(paths, key)?;
    if !path.is_file() {
        return Err(Error::Invalid(format!("{} does not exist yet", path.display())));
    }
    Command::new(cmd::LAUNCH_EDITOR)
        .arg(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Error::Invalid(format!("could not run {}: {e}", cmd::LAUNCH_EDITOR)))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hypr_keys_are_limited_to_known_files() {
        let p = Paths::new("/h", "/s");
        assert_eq!(resolve(&p, "hypr:input").unwrap(), PathBuf::from("/h/.config/hypr/input.lua"));
        assert!(resolve(&p, "hypr:../../etc/passwd").is_err());
        assert!(resolve(&p, "hypr:hyprland").is_err());
    }

    #[test]
    fn finds_lines() {
        assert_eq!(find_line("a\n  \"idle\": {\nb", "\"idle\""), Some(2));
        assert_eq!(find_line("a", "z"), None);
    }
}
