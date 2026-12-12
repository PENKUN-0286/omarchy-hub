//! `~/.config/omarchy/shell.json`.
//!
//! Omarchy treats a customized file as the single source of truth (no merge with
//! the defaults), so a missing file is first seeded with the full shipped default.
//! Unknown keys are kept: `serde_json` runs with `preserve_order`.

use crate::hub::Plan;
use crate::{atomic, Error, Paths, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;

/// Sections of `bar.layout` in display order. Others found in a file are kept and listed after these.
pub const BAR_SECTIONS: [&str; 6] = ["left", "centerBegin", "center", "centerEnd", "right", "tray"];

pub const CUSTOMIZED_NOTICE: &str =
    "This file is customized. New defaults added by Omarchy updates are not applied automatically.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Parsed from the user's own file.
    User,
    /// The user has no file yet; content comes from the shipped default.
    SeededFromDefault,
}

/// What the UI may change on this page. `None` leaves a key untouched.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Edits {
    pub idle_screensaver: Option<u32>,
    pub idle_lock: Option<u32>,
    pub bar_position: Option<String>,
    /// Widget ids per bar section. Only the listed sections are rewritten.
    pub bar_layout: Option<BTreeMap<String, Vec<String>>>,
    /// Full widget objects per bar section (`{ "id": ..., <options> }`), written as given.
    /// Used by the editor so per-widget options (e.g. the clock's `format`) can change.
    pub bar_widgets: Option<BTreeMap<String, Vec<Value>>>,
}

#[derive(Debug, Clone)]
pub struct ShellJson {
    pub value: Value,
    pub origin: Origin,
    path: std::path::PathBuf,
    before: Option<Vec<u8>>,
    mode: Option<u32>,
}

/// Same shape Omarchy writes: 2-space indent, trailing newline.
pub fn render(value: &Value) -> Vec<u8> {
    let mut bytes = serde_json::to_vec_pretty(value).expect("a Value always serializes");
    bytes.push(b'\n');
    bytes
}

fn parse(path: &std::path::Path, bytes: &[u8]) -> Result<Value> {
    serde_json::from_slice(bytes).map_err(|source| Error::Json { path: path.to_path_buf(), source })
}

impl ShellJson {
    pub fn load(paths: &Paths) -> Result<Self> {
        let path = paths.shell_json();
        match fs::read(&path) {
            Ok(bytes) => {
                let value = parse(&path, &bytes)?;
                let mode = atomic::mode_of(&path);
                Ok(Self { value, origin: Origin::User, path, before: Some(bytes), mode })
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let def = paths.default_shell_json();
                let bytes = fs::read(&def).map_err(|e| Error::io(&def, e))?;
                let value = parse(&def, &bytes)?;
                // Omarchy keeps this file private (0600).
                Ok(Self { value, origin: Origin::SeededFromDefault, path, before: None, mode: Some(0o600) })
            }
            Err(e) => Err(Error::io(&path, e)),
        }
    }

    pub fn is_customized(&self) -> bool {
        self.origin == Origin::User
    }

    pub fn get(&self, path: &[&str]) -> Option<&Value> {
        path.iter().try_fold(&self.value, |v, k| v.get(*k))
    }

    /// Set a value, creating intermediate objects. Never touches sibling keys.
    pub fn set(&mut self, path: &[&str], new: Value) -> Result<()> {
        let (last, parents) = path.split_last().ok_or_else(|| Error::BadPath(String::new()))?;
        let mut cur = &mut self.value;
        for (i, key) in parents.iter().enumerate() {
            let obj = cur.as_object_mut().ok_or_else(|| Error::BadPath(path[..i].join(".")))?;
            cur = obj.entry(key.to_string()).or_insert_with(|| Value::Object(Map::new()));
        }
        cur.as_object_mut().ok_or_else(|| Error::BadPath(path.join(".")))?.insert(last.to_string(), new);
        Ok(())
    }

    /// Idle timers in seconds; 0 disables a timer.
    pub fn set_idle(&mut self, screensaver_secs: u32, lock_secs: u32) -> Result<()> {
        self.set(&["idle", "screensaver"], Value::from(screensaver_secs))?;
        self.set(&["idle", "lock"], Value::from(lock_secs))
    }

    pub fn set_bar_position(&mut self, position: &str) -> Result<()> {
        if !["top", "bottom", "left", "right"].contains(&position) {
            return Err(Error::Invalid(format!("bar position {position:?}")));
        }
        self.set(&["bar", "position"], Value::from(position))
    }

    pub fn apply_edits(&mut self, e: &Edits) -> Result<()> {
        if let Some(v) = e.idle_screensaver {
            self.set(&["idle", "screensaver"], Value::from(v))?;
        }
        if let Some(v) = e.idle_lock {
            self.set(&["idle", "lock"], Value::from(v))?;
        }
        if let Some(p) = &e.bar_position {
            self.set_bar_position(p)?;
        }
        if let Some(l) = &e.bar_layout {
            self.set_bar_layout(l)?;
        }
        if let Some(w) = &e.bar_widgets {
            self.set_bar_widgets(w)?;
        }
        Ok(())
    }

    /// Widget ids per section: the known sections first (empty when absent), then any others in file order.
    pub fn bar_layout(&self) -> Vec<(String, Vec<String>)> {
        let obj = self.get(&["bar", "layout"]).and_then(|v| v.as_object());
        let ids = |name: &str| -> Vec<String> {
            obj.and_then(|o| o.get(name))
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(widget_id).collect())
                .unwrap_or_default()
        };
        let mut out: Vec<(String, Vec<String>)> = BAR_SECTIONS.iter().map(|n| (n.to_string(), ids(n))).collect();
        if let Some(o) = obj {
            for k in o.keys().filter(|k| !BAR_SECTIONS.contains(&k.as_str())) {
                out.push((k.clone(), ids(k)));
            }
        }
        out
    }

    /// Rewrite the given sections from widget ids. A widget keeps its existing object
    /// (its options such as `format`) when it already lives in one of the given sections;
    /// an id that is new becomes `{ "id": ... }`. Sections not given are left untouched.
    pub fn set_bar_layout(&mut self, layout: &BTreeMap<String, Vec<String>>) -> Result<()> {
        for (name, ids) in layout {
            if !BAR_SECTIONS.contains(&name.as_str()) && self.get(&["bar", "layout", name]).is_none() {
                return Err(Error::Invalid(format!("unknown bar section {name:?}")));
            }
            if ids.iter().any(|i| i.trim().is_empty()) {
                return Err(Error::Invalid(format!("empty widget id in {name}")));
            }
        }
        // Make sure bar.layout exists as an object.
        if !self.get(&["bar", "layout"]).is_some_and(|v| v.is_object()) {
            self.set(&["bar", "layout"], Value::Object(Map::new()))?;
        }
        let obj = self.value.pointer_mut("/bar/layout").and_then(|v| v.as_object_mut()).expect("layout was just ensured");

        let mut pool: HashMap<String, VecDeque<Value>> = HashMap::new();
        for name in layout.keys() {
            if let Some(arr) = obj.get(name).and_then(|v| v.as_array()) {
                for w in arr {
                    if let Some(id) = widget_id(w) {
                        pool.entry(id).or_default().push_back(w.clone());
                    }
                }
            }
        }
        for (name, ids) in layout {
            // Do not invent an empty section the file never had.
            if ids.is_empty() && !obj.contains_key(name) {
                continue;
            }
            let arr: Vec<Value> = ids
                .iter()
                .map(|id| pool.get_mut(id).and_then(|q| q.pop_front()).unwrap_or_else(|| serde_json::json!({ "id": id })))
                .collect();
            obj.insert(name.clone(), Value::Array(arr));
        }
        Ok(())
    }

    /// Every widget object per section, known sections first.
    pub fn bar_widgets(&self) -> Vec<(String, Vec<Value>)> {
        let obj = self.get(&["bar", "layout"]).and_then(|v| v.as_object());
        let items = |name: &str| -> Vec<Value> {
            obj.and_then(|o| o.get(name))
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|w| widget_id(w).map(|id| if w.is_object() { w.clone() } else { serde_json::json!({ "id": id }) })).collect())
                .unwrap_or_default()
        };
        let mut out: Vec<(String, Vec<Value>)> = BAR_SECTIONS.iter().map(|n| (n.to_string(), items(n))).collect();
        if let Some(o) = obj {
            for k in o.keys().filter(|k| !BAR_SECTIONS.contains(&k.as_str())) {
                out.push((k.clone(), items(k)));
            }
        }
        out
    }

    /// Write whole widget objects into the given sections (others untouched). Each must be an
    /// object with a non-empty string `id`. A section the file never had is not invented empty.
    pub fn set_bar_widgets(&mut self, widgets: &BTreeMap<String, Vec<Value>>) -> Result<()> {
        for (name, list) in widgets {
            if !BAR_SECTIONS.contains(&name.as_str()) && self.get(&["bar", "layout", name]).is_none() {
                return Err(Error::Invalid(format!("unknown bar section {name:?}")));
            }
            for w in list {
                let ok = w.as_object().and_then(|o| o.get("id")).and_then(|i| i.as_str()).is_some_and(|i| !i.trim().is_empty());
                if !ok {
                    return Err(Error::Invalid(format!("widget in {name} needs a non-empty string id")));
                }
            }
        }
        if !self.get(&["bar", "layout"]).is_some_and(|v| v.is_object()) {
            self.set(&["bar", "layout"], Value::Object(Map::new()))?;
        }
        let obj = self.value.pointer_mut("/bar/layout").and_then(|v| v.as_object_mut()).expect("layout was just ensured");
        for (name, list) in widgets {
            if list.is_empty() && !obj.contains_key(name) {
                continue;
            }
            obj.insert(name.clone(), Value::Array(list.clone()));
        }
        Ok(())
    }

    /// `bar.background`: none, opaque or glassy. An older file may carry `bar.transparent` instead.
    pub fn bar_background(&self) -> String {
        match self.get(&["bar", "background"]).and_then(|v| v.as_str()) {
            Some(b) => b.to_string(),
            None if self.get(&["bar", "transparent"]).and_then(|v| v.as_bool()) == Some(false) => "opaque".into(),
            None => "none".into(),
        }
    }

    /// The bar plugin in use (`bar.id`), `omarchy.bar` when unset.
    pub fn bar_plugin(&self) -> String {
        self.get(&["bar", "id"]).and_then(|v| v.as_str()).unwrap_or("omarchy.bar").to_string()
    }

    pub fn plan(&self) -> Plan {
        Plan {
            target: self.path.clone(),
            before: self.before.clone(),
            after: render(&self.value),
            mode: self.mode,
            label: "shell.json".into(),
        }
    }
}

/// A widget entry is `{ "id": "..." , ... }` (a bare string is tolerated).
fn widget_id(v: &Value) -> Option<String> {
    v.get("id").and_then(|i| i.as_str()).or_else(|| v.as_str()).map(str::to_string)
}
