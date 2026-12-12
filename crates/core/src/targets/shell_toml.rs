//! `~/.config/omarchy/shell.toml`: a machine-level override layer on top of the theme's
//! `shell.toml`. Only changed keys are written. The shell parses it line by line, so this
//! module edits lines too (no TOML round trip) and sticks to `key = value` forms.

use crate::hub::Plan;
use crate::{Error, Paths, Result};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Number { min: f64, max: f64, step: f64 },
    Bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Field {
    pub section: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
}

const fn num(min: f64, max: f64, step: f64) -> Kind {
    Kind::Number { min, max, step }
}

/// The keys the page offers (from `default/themed/shell.toml.tpl`).
pub const FIELDS: &[Field] = &[
    Field { section: "font", key: "base-size", label: "文字サイズの基準 (px)", kind: num(8.0, 32.0, 1.0) },
    Field { section: "bar", key: "size-horizontal", label: "バーの高さ（上/下）", kind: num(16.0, 80.0, 1.0) },
    Field { section: "bar", key: "size-vertical", label: "バーの幅（左/右）", kind: num(16.0, 80.0, 1.0) },
    Field { section: "bar", key: "scale-with-font", label: "バーを文字サイズに連動", kind: Kind::Bool },
    Field { section: "bar", key: "background-alpha", label: "バー背景の不透明度", kind: num(0.0, 1.0, 0.05) },
    Field { section: "spacing", key: "scale", label: "余白の倍率", kind: num(0.5, 2.0, 0.05) },
    Field { section: "spacing", key: "scale-with-font", label: "余白を文字サイズに連動", kind: Kind::Bool },
    Field { section: "popups", key: "background-alpha", label: "ポップアップ背景の不透明度", kind: num(0.0, 1.0, 0.05) },
    Field { section: "tooltip", key: "background-alpha", label: "ツールチップ背景の不透明度", kind: num(0.0, 1.0, 0.05) },
];

pub fn field(id: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|f| format!("{}.{}", f.section, f.key) == id)
}

/// Validate and normalise a value for a field.
pub fn check_value(f: &Field, raw: &str) -> std::result::Result<String, String> {
    match f.kind {
        Kind::Bool => match raw.trim() {
            v @ ("true" | "false") => Ok(v.to_string()),
            _ => Err(format!("{} must be true or false", f.key)),
        },
        Kind::Number { min, max, .. } => {
            let n: f64 = raw.trim().parse().map_err(|_| format!("{} must be a number", f.key))?;
            if !n.is_finite() || n < min || n > max {
                return Err(format!("{} must be between {min} and {max}", f.key));
            }
            Ok(if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n}") })
        }
    }
}

pub struct ShellToml {
    lines: Vec<String>,
    path: PathBuf,
    before: Option<Vec<u8>>,
}

fn header(line: &str) -> Option<&str> {
    let t = line.trim();
    let inner = t.strip_prefix('[')?.split(']').next()?;
    Some(inner)
}

fn key_of(line: &str) -> Option<&str> {
    let t = line.trim_start();
    if t.starts_with('#') || t.starts_with('[') {
        return None;
    }
    Some(t.split('=').next()?.trim()).filter(|_| t.contains('='))
}

/// Value text of a `key = value  # comment` line.
fn value_of(line: &str) -> String {
    let rest = line.split_once('=').map(|x| x.1).unwrap_or("").trim();
    let rest = match rest.chars().next() {
        Some(q @ ('"' | '\'')) => return rest[1..].split(q).next().unwrap_or("").to_string(),
        _ => rest,
    };
    rest.split('#').next().unwrap_or("").trim().to_string()
}

impl ShellToml {
    pub fn parse(text: &str, path: PathBuf, before: Option<Vec<u8>>) -> Self {
        Self { lines: text.lines().map(str::to_string).collect(), path, before }
    }

    pub fn load(path: PathBuf) -> Result<Self> {
        match fs::read(&path) {
            Ok(b) => {
                let text = String::from_utf8_lossy(&b).into_owned();
                Ok(Self::parse(&text, path, Some(b)))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::parse("", path, None)),
            Err(e) => Err(Error::io(&path, e)),
        }
    }

    /// (start, end) line indexes of a section body, end exclusive.
    fn section(&self, name: &str) -> Option<(usize, usize)> {
        let start = self.lines.iter().position(|l| header(l) == Some(name))? + 1;
        let end = self.lines[start..].iter().position(|l| header(l).is_some()).map_or(self.lines.len(), |p| start + p);
        Some((start, end))
    }

    fn find(&self, section: &str, key: &str) -> Option<usize> {
        let (s, e) = self.section(section)?;
        (s..e).find(|&i| key_of(&self.lines[i]) == Some(key))
    }

    pub fn get(&self, section: &str, key: &str) -> Option<String> {
        self.find(section, key).map(|i| value_of(&self.lines[i]))
    }

    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        let line = format!("{key} = {value}");
        if let Some(i) = self.find(section, key) {
            self.lines[i] = line;
        } else if let Some((s, e)) = self.section(section) {
            let mut at = e;
            while at > s && self.lines[at - 1].trim().is_empty() {
                at -= 1;
            }
            self.lines.insert(at, line);
        } else {
            if self.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                self.lines.push(String::new());
            }
            self.lines.push(format!("[{section}]"));
            self.lines.push(line);
        }
    }

    /// Drop an override. An emptied section header goes with it.
    pub fn unset(&mut self, section: &str, key: &str) {
        let Some(i) = self.find(section, key) else { return };
        self.lines.remove(i);
        if let Some((s, e)) = self.section(section) {
            if self.lines[s..e].iter().all(|l| l.trim().is_empty()) {
                self.lines.drain(s - 1..e);
                while self.lines.last().is_some_and(|l| l.trim().is_empty()) {
                    self.lines.pop();
                }
            }
        }
    }

    pub fn plan(&self) -> Plan {
        let mut text = self.lines.join("\n");
        if !text.is_empty() {
            text.push('\n');
        }
        Plan { target: self.path.clone(), before: self.before.clone(), after: text.into_bytes(), mode: Some(0o644), label: "shell.toml".into() }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldView {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// The value in effect (override, else the theme's, else the stock template's).
    pub value: String,
    pub overridden: bool,
}

/// `Some(v)` sets an override; `None` removes it.
pub type Edits = BTreeMap<String, Option<String>>;

fn theme_defaults(paths: &Paths) -> Vec<ShellToml> {
    let theme = paths.current_theme_colors().with_file_name("shell.toml");
    let tpl = paths.omarchy_share.join("default/themed/shell.toml.tpl");
    [theme, tpl].into_iter().filter_map(|p| ShellToml::load(p).ok()).collect()
}

pub fn view(paths: &Paths) -> Result<Vec<FieldView>> {
    let user = ShellToml::load(paths.shell_toml())?;
    let base = theme_defaults(paths);
    Ok(FIELDS
        .iter()
        .map(|f| {
            let over = user.get(f.section, f.key);
            let value = over.clone().or_else(|| base.iter().find_map(|b| b.get(f.section, f.key))).unwrap_or_default();
            let (kind, min, max, step) = match f.kind {
                Kind::Bool => ("bool", 0.0, 1.0, 1.0),
                Kind::Number { min, max, step } => ("number", min, max, step),
            };
            FieldView { id: format!("{}.{}", f.section, f.key), label: f.label.into(), kind: kind.into(), min, max, step, value, overridden: over.is_some() }
        })
        .collect())
}

pub fn plan_edit(paths: &Paths, edits: &Edits) -> Result<Plan> {
    let mut t = ShellToml::load(paths.shell_toml())?;
    for (id, v) in edits {
        let f = field(id).ok_or_else(|| Error::Invalid(format!("unknown appearance key {id:?}")))?;
        match v {
            Some(raw) => t.set(f.section, f.key, &check_value(f, raw).map_err(Error::Invalid)?),
            None => t.unset(f.section, f.key),
        }
    }
    Ok(t.plan())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> ShellToml {
        ShellToml::parse(s, PathBuf::from("shell.toml"), None)
    }
    fn out(t: &ShellToml) -> String {
        String::from_utf8(t.plan().after).unwrap()
    }

    #[test]
    fn sets_updates_and_creates_sections() {
        let mut x = t("# mine\n[font]\nbase-size = 12 # big\n\n[bar]\nsize-horizontal = 30\n");
        assert_eq!(x.get("font", "base-size").as_deref(), Some("12"));
        x.set("font", "base-size", "14");
        x.set("bar", "background-alpha", "0.5");
        x.set("spacing", "scale", "1.2");
        assert_eq!(out(&x), "# mine\n[font]\nbase-size = 14\n\n[bar]\nsize-horizontal = 30\nbackground-alpha = 0.5\n\n[spacing]\nscale = 1.2\n");
    }

    #[test]
    fn unset_removes_empty_section() {
        let mut x = t("[font]\nbase-size = 14\n\n[bar]\nsize-horizontal = 30\n");
        x.unset("bar", "size-horizontal");
        assert_eq!(out(&x), "[font]\nbase-size = 14\n");
        x.unset("font", "base-size");
        assert_eq!(out(&x), "");
    }

    #[test]
    fn validates_values() {
        let f = field("bar.background-alpha").unwrap();
        assert_eq!(check_value(f, "0.5").unwrap(), "0.5");
        assert!(check_value(f, "2").is_err());
        assert!(check_value(f, "x\n[evil]").is_err());
        let b = field("bar.scale-with-font").unwrap();
        assert_eq!(check_value(b, "false").unwrap(), "false");
        assert!(check_value(b, "yes").is_err());
        assert_eq!(check_value(field("font.base-size").unwrap(), "14.0").unwrap(), "14");
    }

    #[test]
    fn same_key_in_two_sections_is_distinct() {
        let x = t("[popups]\nbackground-alpha = 0.8\n[tooltip]\nbackground-alpha = 0.9\n");
        assert_eq!(x.get("popups", "background-alpha").as_deref(), Some("0.8"));
        assert_eq!(x.get("tooltip", "background-alpha").as_deref(), Some("0.9"));
        assert_eq!(x.get("bar", "background-alpha"), None);
    }
}
