//! Listing, cloning and editing themes. Built-in themes live under `/usr/share` and are
//! never written: editing one means cloning it into `~/.config/omarchy/themes/<name>/`
//! first. Activating a theme is the Omarchy CLI's job (`omarchy theme set`).

use crate::hub::{DriftPolicy, Hub, Plan};
use crate::paths::cmd;
use crate::targets::theme::ColorsToml;
use crate::{Error, Paths, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Builtin,
    User,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeInfo {
    pub name: String,
    pub source: Source,
    pub mode: String,
    /// A user theme with the same folder name as a built-in one hides it.
    pub shadows_builtin: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeView {
    pub name: String,
    pub source: Source,
    pub mode: String,
    /// Every string entry except `mode`, in file order.
    pub colors: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeEdits {
    pub mode: Option<String>,
    pub colors: Option<BTreeMap<String, String>>,
}

pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('-')
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn colors_file(dir: &Path) -> PathBuf {
    dir.join("colors.toml")
}

fn dir_of(paths: &Paths, name: &str) -> Result<(PathBuf, Source)> {
    if !valid_name(name) {
        return Err(Error::Invalid(format!("invalid theme name {name:?}")));
    }
    let user = paths.user_themes_dir().join(name);
    if colors_file(&user).is_file() {
        return Ok((user, Source::User));
    }
    let builtin = paths.builtin_themes_dir().join(name);
    if colors_file(&builtin).is_file() {
        return Ok((builtin, Source::Builtin));
    }
    Err(Error::Invalid(format!("unknown theme {name}")))
}

fn subdirs(dir: &Path) -> Vec<String> {
    let Ok(rd) = fs::read_dir(dir) else { return vec![] };
    let mut v: Vec<String> = rd.flatten().filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().into_string().ok()).collect();
    v.sort();
    v
}

pub fn list(paths: &Paths) -> Vec<ThemeInfo> {
    let builtin = subdirs(&paths.builtin_themes_dir());
    let mut out: Vec<ThemeInfo> = Vec::new();
    for name in subdirs(&paths.user_themes_dir()) {
        let Ok(c) = ColorsToml::load(&colors_file(&paths.user_themes_dir().join(&name))) else { continue };
        out.push(ThemeInfo { shadows_builtin: builtin.contains(&name), mode: c.get("mode").unwrap_or_default(), source: Source::User, name });
    }
    for name in builtin {
        if out.iter().any(|t| t.name == name) {
            continue;
        }
        let Ok(c) = ColorsToml::load(&colors_file(&paths.builtin_themes_dir().join(&name))) else { continue };
        out.push(ThemeInfo { name, source: Source::Builtin, mode: c.get("mode").unwrap_or_default(), shadows_builtin: false });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn current(paths: &Paths) -> Option<String> {
    fs::read_to_string(paths.current_theme_name_file()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn get(paths: &Paths, name: &str) -> Result<ThemeView> {
    let (dir, source) = dir_of(paths, name)?;
    let c = ColorsToml::load(&colors_file(&dir))?;
    Ok(ThemeView { name: name.to_string(), source, mode: c.get("mode").unwrap_or_default(), colors: c.string_entries().into_iter().filter(|(k, _)| k != "mode").collect() })
}

/// Dry run of an edit to a **user** theme's `colors.toml`.
pub fn plan_edit(paths: &Paths, name: &str, edits: &ThemeEdits) -> Result<Plan> {
    let (dir, source) = dir_of(paths, name)?;
    if source == Source::Builtin {
        return Err(Error::Invalid(format!("{name} is a built-in theme; clone it first")));
    }
    let mut c = ColorsToml::load(&colors_file(&dir))?;
    if let Some(m) = &edits.mode {
        c.set_mode(m)?;
    }
    for (k, v) in edits.colors.iter().flatten() {
        if c.get(k).is_none() || k == "mode" {
            return Err(Error::Invalid(format!("unknown color key {k:?}")));
        }
        c.set_color(k, v)?;
    }
    let mut plan = c.plan();
    plan.label = format!("theme {name}");
    Ok(plan)
}

const MAX_COPIED_FILE: u64 = 64 * 1024;
const SKIPPED_EXT: [&str; 6] = ["png", "jpg", "jpeg", "webp", "mp4", "webm"];

/// Plans for cloning `source` into `~/.config/omarchy/themes/<new_name>/`: `colors.toml`
/// and the other small text files. Wallpapers and previews are not copied.
pub fn plan_clone(paths: &Paths, source: &str, new_name: &str) -> Result<Vec<Plan>> {
    if !valid_name(new_name) {
        return Err(Error::Invalid(format!("theme name must be lowercase letters, digits and '-': {new_name:?}")));
    }
    if paths.user_themes_dir().join(new_name).exists() || paths.builtin_themes_dir().join(new_name).exists() {
        return Err(Error::Invalid(format!("a theme named {new_name} already exists")));
    }
    let (src, _) = dir_of(paths, source)?;
    let dest = paths.user_themes_dir().join(new_name);
    let mut plans = Vec::new();
    let mut files: Vec<_> = fs::read_dir(&src).map_err(|e| Error::io(&src, e))?.flatten().collect();
    files.sort_by_key(|e| e.file_name());
    for e in files {
        let p = e.path();
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
        // `hardware` marks a theme made for particular hardware; a copy should be available everywhere.
        let ok = e.file_name() != "hardware" && p.is_file() && e.metadata().map(|m| m.len() <= MAX_COPIED_FILE).unwrap_or(false) && !SKIPPED_EXT.contains(&ext.as_str());
        if !ok {
            continue;
        }
        let bytes = fs::read(&p).map_err(|e| Error::io(&p, e))?;
        plans.push(Plan { target: dest.join(e.file_name()), before: None, after: bytes, mode: Some(0o644), label: format!("clone {source} as {new_name}") });
    }
    if !plans.iter().any(|p| p.target.ends_with("colors.toml")) {
        return Err(Error::Invalid(format!("{source} has no colors.toml")));
    }
    Ok(plans)
}

pub fn clone(hub: &Hub, source: &str, new_name: &str) -> Result<Option<String>> {
    let plans = plan_clone(hub.paths(), source, new_name)?;
    hub.apply_all(&format!("clone {source} as {new_name}"), &plans, DriftPolicy::Refuse)
}

/// The 25 colors a theme's `colors.toml` carries, in file order with their group breaks.
pub const COLOR_KEYS: [&str; 25] = [
    "accent", "selection", "muted", "background", "dark_background", "darker_background", "lighter_background",
    "foreground", "dark_foreground", "light_foreground", "bright_foreground", "red", "yellow", "orange", "green",
    "cyan", "blue", "magenta", "brown", "bright_red", "bright_yellow", "bright_green", "bright_cyan",
    "bright_blue", "bright_magenta",
];

fn is_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// A new user theme made only of a palette (for example one extracted from an image).
pub fn plan_create(paths: &Paths, name: &str, mode: &str, colors: &BTreeMap<String, String>) -> Result<Vec<Plan>> {
    if !valid_name(name) {
        return Err(Error::Invalid(format!("theme name must be lowercase letters, digits and '-': {name:?}")));
    }
    if mode != "dark" && mode != "light" {
        return Err(Error::Invalid(format!("mode {mode:?}")));
    }
    if paths.user_themes_dir().join(name).exists() || paths.builtin_themes_dir().join(name).exists() {
        return Err(Error::Invalid(format!("a theme named {name} already exists")));
    }
    let mut text = format!("mode = \"{mode}\"\n");
    for (i, key) in COLOR_KEYS.iter().enumerate() {
        let v = colors.get(*key).ok_or_else(|| Error::Invalid(format!("missing color {key}")))?;
        if !is_hex(v) {
            return Err(Error::Invalid(format!("{key} = {v:?} is not a #rrggbb color")));
        }
        if matches!(i, 0 | 3 | 7 | 11 | 19) {
            text.push('\n');
        }
        text.push_str(&format!("{key} = \"{}\"\n", v.to_lowercase()));
    }
    if let Some(extra) = colors.keys().find(|k| !COLOR_KEYS.contains(&k.as_str())) {
        return Err(Error::Invalid(format!("unknown color {extra}")));
    }
    let target = paths.user_themes_dir().join(name).join("colors.toml");
    Ok(vec![Plan { target, before: None, after: text.into_bytes(), mode: Some(0o644), label: format!("create theme {name}") }])
}

pub fn create(hub: &Hub, name: &str, mode: &str, colors: &BTreeMap<String, String>) -> Result<Option<String>> {
    let plans = plan_create(hub.paths(), name, mode, colors)?;
    hub.apply_all(&format!("create theme {name}"), &plans, DriftPolicy::Refuse)
}

fn run(args: &[&str]) -> std::result::Result<(), String> {
    let out = Command::new(cmd::OMARCHY).args(args).output().map_err(|e| format!("could not run {}: {e}", cmd::OMARCHY))?;
    if out.status.success() {
        Ok(())
    } else {
        let e = String::from_utf8_lossy(&out.stderr);
        Err(if e.trim().is_empty() { String::from_utf8_lossy(&out.stdout).trim().to_string() } else { e.trim().to_string() })
    }
}

/// Make `name` the active theme (Omarchy regenerates every app's colors).
pub fn activate(paths: &Paths, name: &str) -> Result<()> {
    dir_of(paths, name)?;
    run(&["theme", "set", name]).map_err(Error::Invalid)
}

/// Regenerate the active theme after its `colors.toml` was edited.
pub fn refresh() -> Result<()> {
    run(&["theme", "refresh"]).map_err(Error::Invalid)
}

#[cfg(test)]
mod create_tests {
    use super::*;

    fn palette() -> BTreeMap<String, String> {
        COLOR_KEYS.iter().map(|k| (k.to_string(), "#AABBCC".to_string())).collect()
    }

    #[test]
    fn creates_a_complete_colors_toml() {
        let p = Paths::new("/h", "/s");
        let plans = plan_create(&p, "from-photo", "dark", &palette()).unwrap();
        assert_eq!(plans.len(), 1);
        let t = String::from_utf8(plans[0].after.clone()).unwrap();
        assert!(t.starts_with("mode = \"dark\"\n\naccent = \"#aabbcc\""));
        assert_eq!(t.lines().filter(|l| l.contains(" = \"#")).count(), 25);
    }

    #[test]
    fn rejects_incomplete_or_odd_input() {
        let p = Paths::new("/h", "/s");
        let mut c = palette();
        c.remove("red");
        assert!(plan_create(&p, "x", "dark", &c).is_err());
        let mut c = palette();
        c.insert("red".into(), "red".into());
        assert!(plan_create(&p, "x", "dark", &c).is_err());
        let mut c = palette();
        c.insert("evil".into(), "#000000".into());
        assert!(plan_create(&p, "x", "dark", &c).is_err());
        assert!(plan_create(&p, "../x", "dark", &palette()).is_err());
        assert!(plan_create(&p, "x", "sepia", &palette()).is_err());
    }
}
