//! Profiles: the files the hub edits, bundled in one TOML text so a setup (desktop,
//! laptop...) can be saved, copied around and applied again. Saved profiles live in
//! `~/.local/state/omarchy-hub/profiles/`. Applying one goes through the normal
//! plan -> diff -> history flow.

use crate::hub::Plan;
use crate::targets::keybinds;
use crate::{atomic, Error, Paths, Result};
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use toml_edit::{value, DocumentMut, Item, Table};

/// File names a profile may carry, with where each one lives.
fn files(paths: &Paths) -> [(&'static str, PathBuf); 3] {
    [("shell.json", paths.shell_json()), ("shell.toml", paths.shell_toml()), ("omarchy-hub.lua", paths.managed_lua())]
}

pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 48 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn dir(paths: &Paths) -> PathBuf {
    paths.state_dir().join("profiles")
}

fn file(paths: &Paths, name: &str) -> Result<PathBuf> {
    if !valid_name(name) {
        return Err(Error::Invalid(format!("invalid profile name {name:?} (letters, digits, - and _)")));
    }
    Ok(dir(paths).join(format!("{name}.toml")))
}

/// Current settings as profile text. Files that do not exist are left out.
pub fn export(paths: &Paths, name: &str, omarchy_version: &str) -> Result<String> {
    if !valid_name(name) {
        return Err(Error::Invalid(format!("invalid profile name {name:?}")));
    }
    let mut doc = DocumentMut::new();
    let mut meta = Table::new();
    meta["name"] = value(name);
    meta["omarchy"] = value(omarchy_version);
    doc["profile"] = Item::Table(meta);
    let mut f = Table::new();
    for (key, path) in files(paths) {
        match fs::read_to_string(&path) {
            Ok(t) => f[key] = value(t),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io(&path, e)),
        }
    }
    doc["files"] = Item::Table(f);
    Ok(doc.to_string())
}

pub fn save(paths: &Paths, name: &str, omarchy_version: &str) -> Result<()> {
    let text = export(paths, name, omarchy_version)?;
    atomic::write_atomic(paths, &file(paths, name)?, text.as_bytes(), Some(0o644))
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileInfo {
    pub name: String,
}

pub fn list(paths: &Paths) -> Vec<ProfileInfo> {
    let mut v: Vec<String> = fs::read_dir(dir(paths))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".toml").map(str::to_string))
        .filter(|n| valid_name(n))
        .collect();
    v.sort();
    v.into_iter().map(|name| ProfileInfo { name }).collect()
}

pub fn read(paths: &Paths, name: &str) -> Result<String> {
    let p = file(paths, name)?;
    fs::read_to_string(&p).map_err(|e| Error::io(&p, e))
}

pub fn delete(paths: &Paths, name: &str) -> Result<()> {
    atomic::remove(paths, &file(paths, name)?)
}

/// Plans for applying profile text. Only files the profile carries are touched, and
/// every one is validated first.
pub fn plan_import(paths: &Paths, text: &str) -> Result<Vec<Plan>> {
    let doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| Error::Invalid(format!("not a valid profile: {e}")))?;
    let table = doc.get("files").and_then(Item::as_table).ok_or_else(|| Error::Invalid("not a valid profile: no [files] table".into()))?;
    for (k, _) in table.iter() {
        if !files(paths).iter().any(|(n, _)| *n == k) {
            return Err(Error::Invalid(format!("unknown file {k:?} in profile")));
        }
    }
    let mut plans = Vec::new();
    for (key, path) in files(paths) {
        let Some(content) = table.get(key).and_then(Item::as_str) else { continue };
        match key {
            "shell.json" => {
                serde_json::from_str::<serde_json::Value>(content).map_err(|e| Error::Invalid(format!("shell.json in profile: {e}")))?;
            }
            "omarchy-hub.lua" => {
                keybinds::parse(content).map_err(Error::Invalid)?;
            }
            _ => {}
        }
        let before = fs::read(&path).ok();
        plans.push(Plan { target: path, before, after: content.as_bytes().to_vec(), mode: Some(0o644), label: key.into() });
        if key == "omarchy-hub.lua" && keybinds::parse(content).map(|m| !m.binds.is_empty() || !m.unbinds.is_empty()).unwrap_or(false) {
            let main = paths.hypr_dir().join("hyprland.lua");
            let cur = fs::read(&main).map_err(|e| Error::io(&main, e))?;
            let after = keybinds::with_require(&String::from_utf8_lossy(&cur));
            plans.push(Plan { target: main, before: Some(cur), after: after.into_bytes(), mode: None, label: "hyprland.lua".into() });
        }
    }
    if plans.is_empty() {
        return Err(Error::Invalid("the profile carries no files".into()));
    }
    Ok(plans)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> (tempfile::TempDir, Paths) {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(home.join(".config/omarchy")).unwrap();
        fs::create_dir_all(home.join(".config/hypr")).unwrap();
        let p = Paths::new(home, tmp.path().join("share"));
        (tmp, p)
    }

    #[test]
    fn export_import_round_trip() {
        let (_t, p) = env();
        fs::write(p.shell_json(), "{\n  \"bar\": {\"position\": \"top\"}\n}\n").unwrap();
        fs::write(p.shell_toml(), "[font]\nbase-size = 14\n").unwrap();
        let text = export(&p, "laptop", "4.6.0").unwrap();
        fs::write(p.shell_json(), "{}").unwrap();
        fs::write(p.shell_toml(), "").unwrap();
        let plans = plan_import(&p, &text).unwrap();
        assert_eq!(plans.len(), 2);
        let by = |n: &str| plans.iter().find(|x| x.label == n).unwrap();
        assert_eq!(String::from_utf8_lossy(&by("shell.toml").after), "[font]\nbase-size = 14\n");
        assert!(String::from_utf8_lossy(&by("shell.json").after).contains("\"top\""));
    }

    #[test]
    fn rejects_bad_profiles() {
        let (_t, p) = env();
        assert!(plan_import(&p, "nope = ").is_err());
        assert!(plan_import(&p, "[files]\n\"../../.bashrc\" = \"x\"\n").is_err());
        assert!(plan_import(&p, "[files]\n\"shell.json\" = \"{not json\"\n").is_err());
        assert!(plan_import(&p, "[files]\n\"omarchy-hub.lua\" = \"os.execute('x')\"\n").is_err());
        assert!(plan_import(&p, "[files]\n").is_err());
        assert!(!valid_name("../x"));
        assert!(export(&p, "a/b", "4").is_err());
    }

    #[test]
    fn save_list_delete() {
        let (_t, p) = env();
        fs::write(p.shell_json(), "{}").unwrap();
        save(&p, "desk", "4.6.0").unwrap();
        save(&p, "laptop", "4.6.0").unwrap();
        assert_eq!(list(&p).iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["desk", "laptop"]);
        assert!(read(&p, "desk").unwrap().contains("[files]"));
        delete(&p, "desk").unwrap();
        assert_eq!(list(&p).len(), 1);
    }
}
