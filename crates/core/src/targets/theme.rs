//! A theme's `colors.toml`: `mode` plus 23 flat color keys. Edited with
//! `toml_edit` so comments, order and unknown keys survive.

use crate::hub::Plan;
use crate::{Error, Result};
use std::fs;
use std::path::{Path, PathBuf};
use toml_edit::{value, DocumentMut};

pub struct ColorsToml {
    doc: DocumentMut,
    path: PathBuf,
    before: Option<Vec<u8>>,
}

fn valid_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

impl ColorsToml {
    /// Load a theme's colors file. `path` may be a read-only built-in theme (for
    /// reading) or a user theme (for writing); the hub refuses writes outside `~`.
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = fs::read(path).map_err(|e| Error::io(path, e))?;
        let text = String::from_utf8_lossy(&bytes);
        let doc = text.parse::<DocumentMut>().map_err(|e| Error::Toml { path: path.to_path_buf(), message: e.to_string() })?;
        Ok(Self { doc, path: path.to_path_buf(), before: Some(bytes) })
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.doc.get(key).and_then(|v| v.as_str()).map(str::to_string)
    }

    /// All string entries in file order.
    pub fn string_entries(&self) -> Vec<(String, String)> {
        self.doc.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.to_string(), s.to_string()))).collect()
    }

    pub fn set_color(&mut self, key: &str, hex: &str) -> Result<()> {
        if key == "mode" || !valid_hex(hex) {
            return Err(Error::Invalid(format!("{key} = {hex:?}")));
        }
        self.set_string(key, &hex.to_lowercase());
        Ok(())
    }

    /// Replace a string value but keep its surrounding whitespace and trailing comment.
    fn set_string(&mut self, key: &str, new: &str) {
        let decor = self.doc.get(key).and_then(|i| i.as_value()).map(|v| v.decor().clone());
        let mut item = value(new);
        if let (Some(d), Some(v)) = (decor, item.as_value_mut()) {
            *v.decor_mut() = d;
        }
        self.doc[key] = item;
    }

    pub fn set_mode(&mut self, mode: &str) -> Result<()> {
        if mode != "dark" && mode != "light" {
            return Err(Error::Invalid(format!("mode {mode:?}")));
        }
        self.set_string("mode", mode);
        Ok(())
    }

    /// Plan writing this document to `target` (e.g. the user-theme copy of a built-in theme).
    pub fn plan_to(&self, target: PathBuf, before: Option<Vec<u8>>) -> Plan {
        Plan { target, before, after: self.doc.to_string().into_bytes(), mode: Some(0o644), label: "colors.toml".into() }
    }

    pub fn plan(&self) -> Plan {
        self.plan_to(self.path.clone(), self.before.clone())
    }
}

/// All string entries of the active theme's `colors.toml` (for the app's own CSS variables).
pub fn current_colors(paths: &crate::Paths) -> Result<std::collections::BTreeMap<String, String>> {
    let c = ColorsToml::load(&paths.current_theme_colors())?;
    Ok(c.doc.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.to_string(), s.to_string()))).collect())
}
