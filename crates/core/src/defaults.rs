//! Default applications through `omarchy default <kind> [choice]`. The CLI owns the XDG
//! handlers and Omarchy's own settings, so nothing is written by the hub itself.
//! Only kinds that have no launch side effect are exposed (`agent` starts a program).

use crate::paths::cmd;
use serde::Serialize;
use std::process::Command;

pub const KINDS: [&str; 3] = ["browser", "editor", "terminal"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefaultApp {
    pub kind: String,
    pub current: String,
    pub choices: Vec<String>,
}

/// Pulls `omarchy default <kind> [a|b|c]` out of the help text.
pub fn parse_choices(help: &str, kind: &str) -> Vec<String> {
    let prefix = format!("omarchy default {kind} [");
    for line in help.lines() {
        if let Some(rest) = line.trim().strip_prefix(&prefix) {
            if let Some(end) = rest.find(']') {
                return rest[..end].split('|').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            }
        }
    }
    Vec::new()
}

pub fn check_choice(choices: &[String], kind: &str, value: &str) -> Result<(), String> {
    if !KINDS.contains(&kind) {
        return Err(format!("unsupported default kind {kind:?}"));
    }
    if choices.iter().any(|c| c == value) {
        Ok(())
    } else {
        Err(format!("{value:?} is not an available {kind}"))
    }
}

fn run(args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd::OMARCHY).args(args).output().map_err(|e| format!("could not run {}: {e}", cmd::OMARCHY))?;
    let text = String::from_utf8_lossy(if out.status.success() { &out.stdout } else { &out.stderr }).trim().to_string();
    if out.status.success() { Ok(text) } else { Err(text) }
}

/// The getter reports `subl` for Sublime Text; the setter and the help call it `sublime_text`.
pub fn canonical(current: &str) -> &str {
    if current == "subl" { "sublime_text" } else { current }
}

pub fn list() -> Result<Vec<DefaultApp>, String> {
    let help = run(&["default", "--help"])?;
    KINDS
        .iter()
        .map(|k| {
            let current = run(&["default", k])?;
            Ok(DefaultApp { kind: k.to_string(), current: canonical(&current).to_string(), choices: parse_choices(&help, k) })
        })
        .collect()
}

pub fn set(kind: &str, value: &str) -> Result<(), String> {
    let help = run(&["default", "--help"])?;
    check_choice(&parse_choices(&help, kind), kind, value)?;
    run(&["default", kind, value]).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    const HELP: &str = "Default commands:\n  omarchy default agent [local|pi]  Set and launch\n  omarchy default browser [chromium|chrome|firefox]  Set the default browser\n  omarchy default editor [nano|nvim]  x\n";

    #[test]
    fn parses_choices_from_help() {
        assert_eq!(parse_choices(HELP, "browser"), ["chromium", "chrome", "firefox"]);
        assert_eq!(parse_choices(HELP, "editor"), ["nano", "nvim"]);
        assert!(parse_choices(HELP, "terminal").is_empty());
    }

    #[test]
    fn sublime_alias() {
        assert_eq!(canonical("subl"), "sublime_text");
        assert_eq!(canonical("nvim"), "nvim");
    }

    #[test]
    fn rejects_unknown_values_and_agent() {
        let c = parse_choices(HELP, "browser");
        assert!(check_choice(&c, "browser", "firefox").is_ok());
        assert!(check_choice(&c, "browser", "x; rm").is_err());
        assert!(check_choice(&c, "agent", "local").is_err());
    }
}
