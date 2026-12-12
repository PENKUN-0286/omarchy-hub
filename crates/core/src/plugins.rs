//! Read-only view of `omarchy plugin list --json`. Enabling, disabling and
//! installing stay with the Omarchy CLI.

use crate::error::{Error, Result as HubResult};
use crate::hub::Hub;
use crate::paths::cmd;
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub kinds: Vec<String>,
    pub enabled: bool,
    #[serde(default)]
    pub first_party: bool,
    #[serde(default = "yes")]
    pub can_disable: bool,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub cloned_from: String,
}

fn yes() -> bool {
    true
}

impl PluginInfo {
    pub fn is_bar_widget(&self) -> bool {
        self.kinds.iter().any(|k| k == "bar-widget")
    }
}

pub fn parse_list(json: &str) -> Result<Vec<PluginInfo>, String> {
    serde_json::from_str(json).map_err(|e| format!("unexpected plugin list output: {e}"))
}

pub fn list() -> Result<Vec<PluginInfo>, String> {
    let out = Command::new(cmd::OMARCHY)
        .args(["plugin", "list", "--json"])
        .output()
        .map_err(|e| format!("could not run {}: {e}", cmd::OMARCHY))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    parse_list(&String::from_utf8_lossy(&out.stdout))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// Pure decision step: may this plugin be switched to `enabled`?
pub fn check_toggle(all: &[PluginInfo], id: &str, enabled: bool) -> std::result::Result<(), String> {
    if !valid_id(id) {
        return Err(format!("invalid plugin id {id:?}"));
    }
    let p = all.iter().find(|p| p.id == id).ok_or_else(|| format!("unknown plugin {id}"))?;
    if !enabled && !p.can_disable {
        return Err(format!("{} cannot be disabled", p.name));
    }
    Ok(())
}

/// Enable or disable through the Omarchy CLI (it owns the shell.json edit). The change is
/// snapshotted into hub history first. Returns the snapshot id when something changed.
pub fn set_enabled(hub: &Hub, id: &str, enabled: bool) -> HubResult<Option<String>> {
    let all = list().map_err(Error::Invalid)?;
    check_toggle(&all, id, enabled).map_err(Error::Invalid)?;
    let verb = if enabled { "enable" } else { "disable" };
    let target = hub.paths().shell_json();
    hub.with_external_change(&target, &format!("plugin {verb} {id}"), || {
        let out = Command::new(cmd::OMARCHY)
            .args(["plugin", verb, id])
            .output()
            .map_err(|e| format!("could not run {}: {e}", cmd::OMARCHY))?;
        if out.status.success() {
            Ok(())
        } else {
            let msg = String::from_utf8_lossy(&out.stderr);
            let msg = if msg.trim().is_empty() { String::from_utf8_lossy(&out.stdout) } else { msg };
            Err(msg.trim().to_string())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_output_shape_and_filters_bar_widgets() {
        let json = r#"[{"id":"omarchy.clock","name":"Clock","kinds":["bar-widget"],"enabled":true,"active":false,"canDisable":true,"firstParty":true,"clonedFrom":""},
                       {"id":"omarchy.bar","name":"Bar","kinds":["bar"],"enabled":true,"active":true,"canDisable":false,"firstParty":true,"clonedFrom":""}]"#;
        let all = parse_list(json).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all.iter().filter(|p| p.is_bar_widget()).map(|p| p.id.as_str()).collect::<Vec<_>>(), ["omarchy.clock"]);
        assert!(parse_list("nope").is_err());
        assert!(!all[1].can_disable);
    }

    #[test]
    fn toggle_checks() {
        let all = parse_list(r#"[{"id":"a.b","name":"B","kinds":["bar-widget"],"enabled":true,"canDisable":true,"firstParty":false},
                                 {"id":"omarchy.bar","name":"Bar","kinds":["bar"],"enabled":true,"canDisable":false,"firstParty":true}]"#).unwrap();
        assert!(check_toggle(&all, "a.b", false).is_ok());
        assert!(check_toggle(&all, "omarchy.bar", true).is_ok());
        assert!(check_toggle(&all, "omarchy.bar", false).is_err());
        assert!(check_toggle(&all, "nope", true).is_err());
        assert!(check_toggle(&all, "a b; rm -rf", true).is_err());
    }
}
