//! `~/.config/omarchy/extensions/omarchy-menu.jsonc`. The shell strips full-line `//`
//! comments and trailing commas, then parses plain JSON. The hub owns one block of
//! lines between two marker comments; everything else in the file is the user's and is
//! only listed, never rewritten.

use crate::hub::Plan;
use crate::{Error, Paths, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::fs;

const BEGIN: &str = "  // >>> omarchy-hub managed entries (edit them in the app)";
const END: &str = "  // <<< omarchy-hub";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub icon: String,
    pub label: String,
    /// Empty for a submenu row.
    pub action: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HandEntry {
    pub id: String,
    pub label: String,
    pub action: String,
}

/// What the shell does to the file before parsing it.
pub fn strip_jsonc(raw: &str) -> String {
    let mut lines = Vec::new();
    for l in raw.lines() {
        if !l.trim_start().starts_with("//") {
            lines.push(l);
        }
    }
    let s = lines.join("\n");
    let b: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let (mut i, mut in_str, mut esc) = (0, false, false);
    while i < b.len() {
        let c = b[i];
        if in_str {
            out.push(c);
            if esc { esc = false } else if c == '\\' { esc = true } else if c == '"' { in_str = false }
        } else if c == '"' {
            in_str = true;
            out.push(c);
        } else if c == ',' {
            let mut j = i + 1;
            while j < b.len() && b[j].is_whitespace() {
                j += 1;
            }
            if !(j < b.len() && (b[j] == '}' || b[j] == ']')) {
                out.push(c);
            }
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && !id.starts_with('.') && !id.ends_with('.') && !id.contains("..") && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

pub fn check(entries: &[Entry]) -> std::result::Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for e in entries {
        if !valid_id(&e.id) {
            return Err(format!("invalid id {:?} (letters, digits, . - _)", e.id));
        }
        if !seen.insert(&e.id) {
            return Err(format!("id {} appears twice", e.id));
        }
        if e.label.trim().is_empty() {
            return Err(format!("{} needs a label", e.id));
        }
        for v in [&e.icon, &e.label, &e.action, &e.description] {
            if v.chars().any(char::is_control) {
                return Err(format!("{}: fields must be a single line", e.id));
            }
        }
    }
    Ok(())
}

fn render_entry(e: &Entry) -> String {
    let mut m = Map::new();
    if !e.icon.is_empty() {
        m.insert("icon".into(), json!(e.icon));
    }
    m.insert("label".into(), json!(e.label));
    if !e.action.trim().is_empty() {
        m.insert("action".into(), json!(e.action));
    }
    if !e.description.is_empty() {
        m.insert("description".into(), json!(e.description));
    }
    format!("  {}: {},", json!(e.id), Value::Object(m))
}

fn block_range(lines: &[&str]) -> Option<(usize, usize)> {
    let b = lines.iter().position(|l| l.trim() == BEGIN.trim())?;
    let e = b + lines[b..].iter().position(|l| l.trim() == END.trim())?;
    Some((b, e))
}

/// Parse the object from file text (comments and trailing commas allowed).
fn parse_object(text: &str) -> std::result::Result<Map<String, Value>, String> {
    let s = strip_jsonc(text);
    if s.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(&s).map_err(|e| e.to_string())? {
        Value::Object(m) => Ok(match m.get("items") {
            Some(Value::Object(items)) => items.clone(),
            _ => m,
        }),
        _ => Err("the menu file must hold one object".into()),
    }
}

fn entry_from(id: &str, v: &Value) -> Option<Entry> {
    let o = v.as_object()?;
    let s = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    Some(Entry { id: id.into(), icon: s("icon"), label: s("label"), action: s("action"), description: s("description") })
}

#[derive(Debug, Clone, Serialize)]
pub struct MenuView {
    pub managed: Vec<Entry>,
    pub hand: Vec<HandEntry>,
    pub exists: bool,
}

pub fn view_of(text: Option<&str>) -> std::result::Result<MenuView, String> {
    let Some(text) = text else { return Ok(MenuView { managed: vec![], hand: vec![], exists: false }) };
    let lines: Vec<&str> = text.lines().collect();
    let (managed_text, rest) = match block_range(&lines) {
        Some((b, e)) => (lines[b + 1..e].join("\n"), [&lines[..b], &lines[e + 1..]].concat().join("\n")),
        None => (String::new(), text.to_string()),
    };
    let managed = parse_object(&format!("{{\n{managed_text}\n}}"))?.iter().filter_map(|(k, v)| entry_from(k, v)).collect();
    let hand = parse_object(&rest)?
        .iter()
        .map(|(k, v)| HandEntry { id: k.clone(), label: v.get("label").and_then(Value::as_str).unwrap_or("").into(), action: v.get("action").and_then(Value::as_str).unwrap_or("").into() })
        .collect();
    Ok(MenuView { managed, hand, exists: true })
}

pub fn load(paths: &Paths) -> Result<MenuView> {
    let text = fs::read_to_string(paths.menu_extension()).ok();
    view_of(text.as_deref()).map_err(|e| Error::Invalid(format!("omarchy-menu.jsonc: {e}")))
}

/// New file content with the managed block replaced (or added right after the opening brace).
pub fn render(existing: Option<&str>, entries: &[Entry]) -> std::result::Result<String, String> {
    check(entries)?;
    let mut block: Vec<String> = Vec::new();
    if !entries.is_empty() {
        block.push(BEGIN.into());
        block.extend(entries.iter().map(render_entry));
        block.push(END.into());
    }
    let text = existing.unwrap_or("{\n}\n");
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    if let Some((b, e)) = block_range(&lines) {
        out.splice(b..=e, block);
    } else if !block.is_empty() {
        let open = lines.iter().position(|l| l.trim() == "{").ok_or("the file has no line that is just \"{\"; add the entries by hand")?;
        out.splice(open + 1..open + 1, block);
    }
    let mut s = out.join("\n");
    s.push('\n');
    // The result must still be what the shell can read, and must define each id once.
    let obj = parse_object(&s)?;
    let _ = obj;
    Ok(s)
}

pub fn plan_edit(paths: &Paths, entries: &[Entry]) -> Result<Plan> {
    let file = paths.menu_extension();
    let before = fs::read(&file).ok();
    let existing = before.as_deref().map(String::from_utf8_lossy);
    // Refuse to shadow an id the user wrote by hand: the later key would silently win.
    let view = view_of(existing.as_deref()).map_err(|e| Error::Invalid(format!("omarchy-menu.jsonc: {e}")))?;
    if let Some(h) = view.hand.iter().find(|h| entries.iter().any(|e| e.id == h.id)) {
        return Err(Error::Invalid(format!("{} is already defined by hand in omarchy-menu.jsonc", h.id)));
    }
    let after = render(existing.as_deref(), entries).map_err(Error::Invalid)?;
    Ok(Plan { target: file, before, after: after.into_bytes(), mode: Some(0o644), label: "omarchy-menu.jsonc".into() })
}

/// The one entry that puts this app in the Omarchy menu under Setup.
pub fn hub_entry() -> Entry {
    Entry { id: "setup.hub".into(), icon: "󰒓".into(), label: "Omarchy Hub".into(), action: "uwsm-app -- omarchy-hub".into(), description: "Settings hub".into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(id: &str, label: &str, action: &str) -> Entry {
        Entry { id: id.into(), icon: "".into(), label: label.into(), action: action.into(), description: "".into() }
    }
    const SAMPLE: &str = "{\n  // Extend the menu.\n  // \"x\": {\"label\":\"commented\"},\n  \"hand.one\": {\"label\":\"Hand\",\"action\":\"true\"},\n}\n";

    #[test]
    fn adds_block_and_keeps_hand_written_lines() {
        let out = render(Some(SAMPLE), &[e("personal.notes", "Notes", "omarchy-launch-editor ~/notes")]).unwrap();
        assert!(out.starts_with("{\n  // >>> omarchy-hub managed entries"));
        assert!(out.contains("  // Extend the menu.\n"));
        assert!(out.contains("\"hand.one\""));
        let v = view_of(Some(&out)).unwrap();
        assert_eq!(v.managed.len(), 1);
        assert_eq!(v.managed[0].id, "personal.notes");
        assert_eq!(v.hand.len(), 1);
    }

    #[test]
    fn replaces_and_removes_the_block_only() {
        let first = render(Some(SAMPLE), &[e("a.b", "B", "x"), e("a", "A", "")]).unwrap();
        let second = render(Some(&first), &[e("a", "A2", "")]).unwrap();
        assert!(!second.contains("\"a.b\""));
        assert!(second.contains("\"A2\""));
        let gone = render(Some(&second), &[]).unwrap();
        assert_eq!(gone, SAMPLE);
    }

    #[test]
    fn creates_a_file_from_nothing_and_survives_quotes() {
        let en = Entry { id: "x.y".into(), icon: "".into(), label: "Say \"hi\"".into(), action: "echo 'a' \\ \"b\"".into(), description: "".into() };
        let out = render(None, &[en.clone()]).unwrap();
        assert_eq!(view_of(Some(&out)).unwrap().managed, vec![en]);
    }

    #[test]
    fn rejects_bad_entries() {
        assert!(check(&[e("../x", "L", "")]).is_err());
        assert!(check(&[e("a", "L", ""), e("a", "M", "")]).is_err());
        assert!(check(&[e("a", " ", "")]).is_err());
        assert!(check(&[e("a", "L\nM", "")]).is_err());
        assert!(render(Some("not json"), &[e("a", "L", "")]).is_err());
    }

    #[test]
    fn strip_matches_the_shells_rules() {
        assert_eq!(strip_jsonc("{\n // c\n \"a\": [1,],\n}"), "{\n \"a\": [1]\n}");
        // A comma inside a string is not a trailing comma.
        assert_eq!(strip_jsonc("{\"a\":\"x,}\"}"), "{\"a\":\"x,}\"}");
    }
}
