//! Hub cards: open Omarchy's native panels and show a read-only status summary.
//! The panels are not re-implemented (SPEC 1.1); only a closed set of ids is accepted.

use crate::paths::cmd;
use serde::Serialize;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Network,
    Bluetooth,
    Audio,
    Display,
    Power,
}

impl Panel {
    pub fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            "network" => Self::Network,
            "bluetooth" => Self::Bluetooth,
            "audio" => Self::Audio,
            "display" => Self::Display,
            "power" => Self::Power,
            _ => return None,
        })
    }

    /// Panel id in the Omarchy shell (same ids the default keybindings use).
    pub fn shell_id(self) -> &'static str {
        match self {
            Self::Network => "omarchy.network",
            Self::Bluetooth => "omarchy.bluetooth",
            Self::Audio => "omarchy.audio",
            Self::Display => "omarchy.monitor",
            Self::Power => "omarchy.power",
        }
    }

    /// Read-only command whose output summarizes the current state.
    fn status_command(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Network => (cmd::OMARCHY, &["network", "status"]),
            Self::Bluetooth => (cmd::OMARCHY, &["bluetooth", "status", "--json"]),
            Self::Audio => (cmd::WPCTL, &["get-volume", "@DEFAULT_AUDIO_SINK@"]),
            Self::Display => (cmd::OMARCHY, &["monitor", "state"]),
            Self::Power => (cmd::OMARCHY, &["powerprofiles", "list", "--active-state"]),
        }
    }
}

/// `omarchy-shell shell toggle <id>`
pub fn open(panel: Panel) -> Result<(), String> {
    let out = Command::new(cmd::OMARCHY_SHELL)
        .args(["shell", "toggle", panel.shell_id()])
        .output()
        .map_err(|e| format!("could not run {}: {e}", cmd::OMARCHY_SHELL))?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    Err(format!("{} failed ({}): {}", cmd::OMARCHY_SHELL, out.status, stderr.trim()))
}

/// One summary row. `key` is language-neutral; the UI supplies the label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SummaryLine {
    pub key: String,
    pub value: String,
}

fn line(key: &str, value: impl Into<String>) -> SummaryLine {
    SummaryLine { key: key.into(), value: value.into() }
}

/// Run the read-only status command and condense it. If the output has an
/// unexpected shape the raw text is returned as a single `raw` line, never an error.
pub fn summary(panel: Panel) -> Result<Vec<SummaryLine>, String> {
    let raw = status(panel)?;
    let parsed = match panel {
        Panel::Network => parse_network(&raw),
        Panel::Bluetooth => parse_bluetooth(&raw),
        Panel::Audio => parse_audio(&raw),
        Panel::Display => parse_display(&raw),
        Panel::Power => parse_power(&raw),
    };
    Ok(match parsed {
        Some(lines) if !lines.is_empty() => lines,
        _ => vec![line("raw", raw)],
    })
}

/// `omarchy network status`: `wifi<TAB>SSID<TAB>signal<TAB>freq-MHz`
pub fn parse_network(raw: &str) -> Option<Vec<SummaryLine>> {
    let first = raw.lines().next().unwrap_or("").trim();
    if first.is_empty() {
        return Some(vec![line("connection", "none")]);
    }
    let f: Vec<&str> = first.split('\t').collect();
    if f.first() != Some(&"wifi") || f.len() < 4 {
        return Some(vec![line("connection", first)]);
    }
    let ghz = f[3].parse::<f64>().map(|mhz| format!("{:.1} GHz", mhz / 1000.0)).unwrap_or_else(|_| f[3].to_string());
    Some(vec![line("connection", format!("Wi-Fi: {}", f[1])), line("signal", format!("{}%", f[2])), line("band", ghz)])
}

/// `omarchy bluetooth status --json`
pub fn parse_bluetooth(raw: &str) -> Option<Vec<SummaryLine>> {
    let v: serde_json::Value = serde_json::from_str(raw).ok()?;
    let power = v.get("power")?.as_str()?.to_string();
    let devices: Vec<String> = v
        .get("connected")
        .and_then(|c| c.as_array())
        .map(|a| {
            a.iter()
                .map(|d| {
                    let name = d.get("label").or_else(|| d.get("name")).and_then(|n| n.as_str()).unwrap_or("?");
                    match d.get("battery").and_then(|b| b.as_u64()) {
                        Some(b) => format!("{name} ({b}%)"),
                        None => name.to_string(),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    Some(vec![line("power", power), line("connected", if devices.is_empty() { "none".to_string() } else { devices.join(", ") })])
}

/// `wpctl get-volume @DEFAULT_AUDIO_SINK@`: `Volume: 0.40` with an optional ` [MUTED]`
pub fn parse_audio(raw: &str) -> Option<Vec<SummaryLine>> {
    let rest = raw.trim().strip_prefix("Volume:")?.trim();
    let num: f64 = rest.split_whitespace().next()?.parse().ok()?;
    let mut out = vec![line("volume", format!("{}%", (num * 100.0).round() as i64))];
    if rest.contains("[MUTED]") {
        out.push(line("muted", "yes"));
    }
    Some(out)
}

/// `omarchy monitor state` prints some bare lines before the JSON array.
pub fn parse_display(raw: &str) -> Option<Vec<SummaryLine>> {
    let json_line = raw.lines().find(|l| l.trim_start().starts_with('['))?;
    let v: Vec<serde_json::Value> = serde_json::from_str(json_line).ok()?;
    let out: Vec<SummaryLine> = v
        .iter()
        .filter(|m| m.get("enabled").and_then(|e| e.as_bool()).unwrap_or(true))
        .filter_map(|m| {
            let name = m.get("name")?.as_str()?;
            let (w, h) = (m.get("width")?.as_u64()?, m.get("height")?.as_u64()?);
            let hz = m.get("refreshRate").and_then(|r| r.as_f64()).map(|r| format!("@{}Hz", r.round() as i64)).unwrap_or_default();
            let scale = m.get("scale").and_then(|s| s.as_f64()).map(|s| format!(", x{s}")).unwrap_or_default();
            Some(line("monitor", format!("{name}: {w}x{h}{hz}{scale}")))
        })
        .collect();
    Some(out)
}

/// `omarchy powerprofiles list --active-state`: `name<TAB>0|1` per line
pub fn parse_power(raw: &str) -> Option<Vec<SummaryLine>> {
    let active = raw.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        let (name, flag) = (it.next()?, it.next()?);
        (flag == "1").then(|| name.to_string())
    })?;
    Some(vec![line("profile", active)])
}

pub fn status(panel: Panel) -> Result<String, String> {
    let (bin, args) = panel.status_command();
    let out = Command::new(bin).args(args).output().map_err(|e| format!("could not run {bin}: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kv(v: Option<Vec<SummaryLine>>) -> Vec<(String, String)> {
        v.unwrap().into_iter().map(|l| (l.key, l.value)).collect()
    }

    #[test]
    fn network_wifi_and_empty() {
        assert_eq!(kv(parse_network("wifi\tMTHOME-A\t82\t5200.0")), [("connection".into(), "Wi-Fi: MTHOME-A".into()), ("signal".into(), "82%".into()), ("band".into(), "5.2 GHz".into())]);
        assert_eq!(kv(parse_network("")), [("connection".into(), "none".into())]);
        assert_eq!(kv(parse_network("ethernet\teth0")), [("connection".into(), "ethernet\teth0".into())]);
    }

    #[test]
    fn bluetooth_devices_and_none() {
        let on = r#"{"power":"on","connected":[{"label":"Mouse","battery":69},{"name":"Keys"}]}"#;
        assert_eq!(kv(parse_bluetooth(on)), [("power".into(), "on".into()), ("connected".into(), "Mouse (69%), Keys".into())]);
        assert_eq!(kv(parse_bluetooth(r#"{"power":"off","connected":[]}"#))[1].1, "none");
        assert!(parse_bluetooth("not json").is_none());
    }

    #[test]
    fn audio_volume_and_mute() {
        assert_eq!(kv(parse_audio("Volume: 0.40")), [("volume".into(), "40%".into())]);
        assert_eq!(kv(parse_audio("Volume: 0.55 [MUTED]")).len(), 2);
        assert!(parse_audio("garbage").is_none());
    }

    #[test]
    fn display_skips_noise_lines_and_disabled_monitors() {
        let raw = "100\neDP-1\n\n[{\"name\":\"eDP-1\",\"enabled\":true,\"width\":1920,\"height\":1080,\"refreshRate\":143.99899,\"scale\":1},{\"name\":\"HDMI-A-1\",\"enabled\":false,\"width\":1,\"height\":1}]";
        assert_eq!(kv(parse_display(raw)), [("monitor".into(), "eDP-1: 1920x1080@144Hz, x1".into())]);
    }

    #[test]
    fn power_picks_the_active_profile() {
        assert_eq!(kv(parse_power("power-saver\t0\nbalanced\t0\nperformance\t1")), [("profile".into(), "performance".into())]);
        assert!(parse_power("power-saver\t0").is_none());
    }
}
