//! Bar settings that Omarchy applies with side effects, so they go through its CLI
//! (`omarchy bar background` also syncs the compositor blur; `omarchy bar use` switches
//! the bar plugin). Each call is snapshotted into history first.

use crate::error::{Error, Result};
use crate::hub::Hub;
use crate::paths::cmd;
use crate::plugins;
use std::process::Command;

pub const BACKGROUNDS: [&str; 3] = ["none", "opaque", "glassy"];

fn run(args: &[&str]) -> std::result::Result<(), String> {
    let out = Command::new(cmd::OMARCHY).args(args).output().map_err(|e| format!("could not run {}: {e}", cmd::OMARCHY))?;
    if out.status.success() {
        Ok(())
    } else {
        let e = String::from_utf8_lossy(&out.stderr);
        Err(if e.trim().is_empty() { String::from_utf8_lossy(&out.stdout).trim().to_string() } else { e.trim().to_string() })
    }
}

pub fn check_background(value: &str) -> std::result::Result<(), String> {
    if BACKGROUNDS.contains(&value) { Ok(()) } else { Err(format!("bar background must be one of {BACKGROUNDS:?}, not {value:?}")) }
}

pub fn set_background(hub: &Hub, value: &str) -> Result<Option<String>> {
    check_background(value).map_err(Error::Invalid)?;
    let target = hub.paths().shell_json();
    hub.with_external_change(&target, &format!("bar background {value}"), || run(&["bar", "background", value]))
}

/// Only plugins that declare `kinds: ["bar"]` can become the bar.
pub fn check_bar_choice(all: &[plugins::PluginInfo], id: &str) -> std::result::Result<(), String> {
    match all.iter().find(|p| p.id == id) {
        Some(p) if p.kinds.iter().any(|k| k == "bar") => Ok(()),
        Some(p) => Err(format!("{} is not a bar plugin", p.name)),
        None => Err(format!("unknown plugin {id}")),
    }
}

pub fn use_bar(hub: &Hub, id: &str) -> Result<Option<String>> {
    let all = plugins::list().map_err(Error::Invalid)?;
    check_bar_choice(&all, id).map_err(Error::Invalid)?;
    let target = hub.paths().shell_json();
    hub.with_external_change(&target, &format!("bar use {id}"), || run(&["bar", "use", id]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_background_and_bar_choice() {
        assert!(check_background("glassy").is_ok());
        assert!(check_background("cycle").is_err());
        assert!(check_background("").is_err());
        let all = plugins::parse_list(r#"[{"id":"a.bar","name":"A","kinds":["bar"],"enabled":true},{"id":"a.w","name":"W","kinds":["bar-widget"],"enabled":true}]"#).unwrap();
        assert!(check_bar_choice(&all, "a.bar").is_ok());
        assert!(check_bar_choice(&all, "a.w").is_err());
        assert!(check_bar_choice(&all, "x").is_err());
    }
}
