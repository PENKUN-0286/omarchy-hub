//! Custom keybindings live in one file the hub owns (`~/.config/hypr/omarchy-hub.lua`).
//! `hyprland.lua` only gets a single `require` line for it. The hub never parses other Lua:
//! hand-written bindings are listed read-only from `omarchy menu keybindings --print`.

use crate::hub::Plan;
use crate::paths::{cmd, MANAGED_LUA_MODULE};
use crate::{Error, Paths, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bind {
    pub keys: String,
    pub description: String,
    pub command: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Managed {
    /// `o.rebind(...)`: replaces a default of the same keys, or just adds one.
    pub binds: Vec<Bind>,
    /// `hl.unbind(...)`: switches a default off.
    pub unbinds: Vec<String>,
}

const HEADER: &str = "-- Managed by Omarchy Hub. Edit bindings in the app; hand edits are not kept.\n";
const MODS: [&str; 4] = ["SUPER", "SHIFT", "CTRL", "ALT"];

/// "SUPER + SHIFT + W" -> ("ALT|CTRL|SHIFT|SUPER" sorted, "W"). Accepts Hyprland's menu
/// spelling too ("SUPER SHIFT + W").
pub fn normalize(keys: &str) -> Option<String> {
    let (mods, key) = match keys.rsplit_once('+') {
        Some((m, k)) if !k.trim().is_empty() => (m, k.trim()),
        Some(_) => return None,
        None => ("", keys.trim()),
    };
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let mut m: Vec<String> = mods.split(|c: char| c == '+' || c.is_whitespace()).filter(|s| !s.is_empty()).map(str::to_uppercase).collect();
    if m.iter().any(|x| !MODS.contains(&x.as_str())) {
        return None;
    }
    m.sort();
    m.dedup();
    Some(format!("{}|{}", m.join("+"), key.to_uppercase()))
}

pub fn check_bind(b: &Bind) -> std::result::Result<(), String> {
    if normalize(&b.keys).is_none() {
        return Err(format!("invalid keys {:?} (example: SUPER + SHIFT + W)", b.keys));
    }
    for (name, v) in [("description", &b.description), ("command", &b.command)] {
        if v.chars().any(char::is_control) {
            return Err(format!("{name} must be a single line"));
        }
    }
    if b.command.trim().is_empty() {
        return Err("command is empty".into());
    }
    Ok(())
}

pub fn check(m: &Managed) -> std::result::Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for b in &m.binds {
        check_bind(b)?;
        if !seen.insert(normalize(&b.keys).unwrap()) {
            return Err(format!("{} is bound twice", b.keys));
        }
    }
    for k in &m.unbinds {
        let n = normalize(k).ok_or_else(|| format!("invalid keys {k:?}"))?;
        if !seen.insert(n) {
            return Err(format!("{k} is both bound and unbound"));
        }
    }
    Ok(())
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn unquote(s: &str) -> Option<String> {
    let inner = s.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut it = inner.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            out.push(it.next()?);
        } else if c == '"' {
            return None;
        } else {
            out.push(c);
        }
    }
    Some(out)
}

pub fn render(m: &Managed) -> String {
    let mut s = String::from(HEADER);
    for b in &m.binds {
        s.push_str(&format!("o.rebind({}, {}, {})\n", quote(&b.keys), quote(&b.description), quote(&b.command)));
    }
    for k in &m.unbinds {
        s.push_str(&format!("hl.unbind({})\n", quote(k)));
    }
    s
}

/// Splits the argument list of a generated line into its quoted strings.
fn args(inner: &str) -> Option<Vec<String>> {
    let (mut out, mut cur, mut quoted, mut esc) = (Vec::new(), String::new(), false, false);
    for c in inner.chars() {
        if quoted {
            cur.push(c);
            if esc { esc = false } else if c == '\\' { esc = true } else if c == '"' { quoted = false; out.push(unquote(&cur)?); cur.clear(); }
        } else if c == '"' {
            quoted = true;
            cur.push(c);
        } else if c == ',' || c.is_whitespace() {
        } else {
            return None;
        }
    }
    if quoted { None } else { Some(out) }
}

/// Reads back only what `render` writes; any other line is an error (the file was hand-edited).
pub fn parse(text: &str) -> std::result::Result<Managed, String> {
    let mut m = Managed::default();
    for (n, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("--") {
            continue;
        }
        let bad = || format!("line {} was not written by Omarchy Hub: {t}", n + 1);
        if let Some(rest) = t.strip_prefix("o.rebind(").and_then(|r| r.strip_suffix(')')) {
            match args(rest).as_deref() {
                Some([k, d, c]) => m.binds.push(Bind { keys: k.clone(), description: d.clone(), command: c.clone() }),
                _ => return Err(bad()),
            }
        } else if let Some(rest) = t.strip_prefix("hl.unbind(").and_then(|r| r.strip_suffix(')')) {
            match args(rest).as_deref() {
                Some([k]) => m.unbinds.push(k.clone()),
                _ => return Err(bad()),
            }
        } else {
            return Err(bad());
        }
    }
    Ok(m)
}

pub fn load(paths: &Paths) -> Result<Managed> {
    match fs::read_to_string(paths.managed_lua()) {
        Ok(t) => parse(&t).map_err(Error::Invalid),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Managed::default()),
        Err(e) => Err(Error::io(&paths.managed_lua(), e)),
    }
}

/// Make sure `hyprland.lua` requires the managed module, placing it after `hypr.autostart`.
pub fn with_require(text: &str) -> String {
    let line = format!("require(\"{MANAGED_LUA_MODULE}\")");
    if text.lines().any(|l| l.trim() == line) {
        return text.to_string();
    }
    let mut lines: Vec<&str> = text.lines().collect();
    let is_req = |l: &&str| l.trim_start().starts_with("require(\"hypr.");
    let at = lines.iter().rposition(|l| l.contains("require(\"hypr.autostart\")")).or_else(|| lines.iter().rposition(is_req));
    match at {
        Some(i) => lines.insert(i + 1, &line),
        None => lines.push(&line),
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

pub fn plan_edit(paths: &Paths, m: &Managed) -> Result<Vec<Plan>> {
    check(m).map_err(Error::Invalid)?;
    let file = paths.managed_lua();
    let before = fs::read(&file).ok();
    let mut plans = vec![Plan { target: file, before, after: render(m).into_bytes(), mode: Some(0o644), label: "omarchy-hub.lua".into() }];
    if !m.binds.is_empty() || !m.unbinds.is_empty() {
        let main = paths.hypr_dir().join("hyprland.lua");
        let text = fs::read(&main).map_err(|e| Error::io(&main, e))?;
        let after = with_require(&String::from_utf8_lossy(&text));
        plans.push(Plan { target: main, before: Some(text), after: after.into_bytes(), mode: None, label: "hyprland.lua".into() });
    }
    Ok(plans)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listed {
    pub keys: String,
    pub description: String,
}

pub fn parse_listing(out: &str) -> Vec<Listed> {
    out.lines()
        .filter_map(|l| {
            let (k, d) = l.split_once('→')?;
            Some(Listed { keys: k.trim().to_string(), description: d.trim().to_string() })
        })
        .collect()
}

/// Everything Hyprland currently binds (defaults, hand-written and hub-managed).
pub fn listing() -> std::result::Result<Vec<Listed>, String> {
    let out = Command::new(cmd::OMARCHY).args(["menu", "keybindings", "--print"]).output().map_err(|e| format!("could not run {}: {e}", cmd::OMARCHY))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(parse_listing(&String::from_utf8_lossy(&out.stdout)))
}

fn replaces_message(english: bool, keys: &str, description: &str) -> String {
    if english {
        format!("{keys} replaces the default \"{description}\"")
    } else {
        format!("{keys} は既定の「{description}」を置き換えます")
    }
}

/// Warnings for keys that already do something else. `saved` are the hub's own current
/// bindings, which are not conflicts with themselves.
pub fn conflicts(existing: &[Listed], saved: &Managed, wanted: &Managed) -> Vec<String> {
    let own: std::collections::BTreeSet<String> = saved.binds.iter().filter_map(|b| normalize(&b.keys)).collect();
    let mut out = Vec::new();
    for b in &wanted.binds {
        let Some(n) = normalize(&b.keys) else { continue };
        if own.contains(&n) {
            continue;
        }
        for e in existing {
            if e.keys.split(" / ").filter_map(normalize).any(|x| x == n) {
                out.push(replaces_message(crate::lang::is_en(), &b.keys, &e.description));
            }
        }
    }
    out
}

/// Ask Hyprland to re-read its config. Best effort: a missing `hyprctl` is not an error.
pub fn reload() {
    let _ = Command::new("hyprctl").arg("reload").output();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(k: &str, d: &str, c: &str) -> Bind {
        Bind { keys: k.into(), description: d.into(), command: c.into() }
    }

    #[test]
    fn round_trips_with_quotes_and_backslashes() {
        let m = Managed { binds: vec![b("SUPER + SHIFT + W", "Say \"hi\"", "notify-send 'a\\b' \"x\"")], unbinds: vec!["SUPER + K".into()] };
        assert_eq!(parse(&render(&m)).unwrap(), m);
    }

    #[test]
    fn refuses_hand_written_lines() {
        assert!(parse("-- c\no.bind(\"A\", \"b\", \"c\")\n").is_err());
        assert!(parse("os.execute(\"x\")\n").is_err());
        assert!(parse("o.rebind(\"A\", \"b\", \"c\") os.execute(\"x\")\n").is_err());
    }

    #[test]
    fn normalizes_both_spellings() {
        assert_eq!(normalize("SUPER + SHIFT + W"), normalize("shift super + w"));
        assert_eq!(normalize("SUPER + SHIFT + W").unwrap(), "SHIFT+SUPER|W");
        assert!(normalize("SUPER + ").is_none());
        assert!(normalize("HYPER + W").is_none());
        assert!(normalize("SUPER + W\")os.exit(").is_none());
    }

    #[test]
    fn checks_duplicates_and_commands() {
        let dup = Managed { binds: vec![b("SUPER + W", "", "a"), b("W SUPER + w", "", "b")], unbinds: vec![] };
        assert!(check(&dup).is_err());
        assert!(check_bind(&b("SUPER + W", "x", "")).is_err());
        assert!(check_bind(&b("SUPER + W", "x", "a\nb")).is_err());
        let both = Managed { binds: vec![b("SUPER + W", "", "a")], unbinds: vec!["SUPER + W".into()] };
        assert!(check(&both).is_err());
    }

    #[test]
    fn require_goes_after_autostart_once() {
        let t = "require(\"hypr.bindings\")\nrequire(\"hypr.autostart\")\n\nrequire(\"default.hypr.toggles\")\n";
        let o = with_require(t);
        assert_eq!(o, "require(\"hypr.bindings\")\nrequire(\"hypr.autostart\")\nrequire(\"hypr.omarchy-hub\")\n\nrequire(\"default.hypr.toggles\")\n");
        assert_eq!(with_require(&o), o);
    }

    #[test]
    fn lists_and_detects_conflicts() {
        let l = parse_listing("SUPER SHIFT + RETURN                → ブラウザー\nSUPER + W / SUPER + Q               → 閉じる\n");
        assert_eq!(l.len(), 2);
        let w = Managed { binds: vec![b("SUPER + SHIFT + RETURN", "x", "y"), b("SUPER + Q", "x", "y"), b("SUPER + Z", "x", "y")], unbinds: vec![] };
        let c = conflicts(&l, &Managed::default(), &w);
        assert_eq!(c.len(), 2);
        // Our own saved bindings are not conflicts with themselves.
        assert!(conflicts(&l, &w, &w).is_empty());
    }

    #[test]
    fn conflict_warning_follows_the_interface_language() {
        assert!(replaces_message(true, "SUPER + W", "Close").contains("replaces the default"));
        assert!(replaces_message(false, "SUPER + W", "Close").contains("置き換えます"));
    }
}
