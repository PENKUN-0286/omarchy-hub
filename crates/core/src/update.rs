//! Omarchy updates. `omarchy update` and `omarchy channel set` need sudo, so the hub
//! only checks status and opens the real command in Omarchy's own floating terminal,
//! where the password prompt and the progress live. Nothing here runs as root.

use crate::paths::cmd;
use serde::Serialize;
use std::process::{Command, Stdio};

/// `dev` links Omarchy to a source checkout and is for Omarchy developers only.
pub const CHANNELS: [&str; 3] = ["stable", "rc", "edge"];
pub const LOG_FILE: &str = "/tmp/omarchy-update.log";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub channel: String,
    pub pending: Vec<String>,
    pub up_to_date: bool,
}

pub fn check_channel(c: &str) -> Result<(), String> {
    if CHANNELS.contains(&c) { Ok(()) } else { Err(format!("channel must be one of {CHANNELS:?}, not {c:?}")) }
}

/// Lines of `omarchy update available`; its "up to date" line is not an update.
pub fn parse_pending(out: &str) -> Vec<String> {
    out.lines().map(str::trim).filter(|l| !l.is_empty() && *l != "Omarchy is up to date").map(str::to_string).collect()
}

/// Terminal output made readable: colors and cursor codes removed, carriage returns folded.
pub fn clean_log(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => {
                if chars.peek() == Some(&'[') {
                    chars.next();
                    for n in chars.by_ref() {
                        if n.is_ascii_alphabetic() {
                            break;
                        }
                    }
                } else if chars.peek() == Some(&']') {
                    // OSC: skip to BEL or ST.
                    for n in chars.by_ref() {
                        if n == '\x07' {
                            break;
                        }
                    }
                } else {
                    chars.next();
                }
            }
            '\r' => {
                if chars.peek() != Some(&'\n') {
                    // A redraw of the same line: drop what was there.
                    while out.chars().last().is_some_and(|l| l != '\n') {
                        out.pop();
                    }
                }
            }
            c if c.is_control() && c != '\n' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

pub fn tail(text: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(max_lines)..].join("\n")
}

fn run(args: &[&str]) -> (bool, String) {
    match Command::new(cmd::OMARCHY).args(args).output() {
        Ok(o) => (o.status.success(), String::from_utf8_lossy(&o.stdout).trim().to_string()),
        Err(_) => (false, String::new()),
    }
}

pub fn status() -> UpdateStatus {
    let (_, channel) = run(&["channel", "current"]);
    // Exit status 1 means "nothing to update"; the list is on stdout either way.
    let (_, out) = run(&["update", "available"]);
    let pending = parse_pending(&out);
    UpdateStatus { channel, up_to_date: pending.is_empty(), pending }
}

fn launch(args: &[&str]) -> Result<(), String> {
    let mut c = Command::new(cmd::LAUNCH_PRESENTED);
    c.arg(cmd::OMARCHY).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c.spawn().map(|_| ()).map_err(|e| format!("could not run {}: {e}", cmd::LAUNCH_PRESENTED))
}

pub fn launch_update() -> Result<(), String> {
    launch(&["update"])
}

pub fn launch_channel(channel: &str) -> Result<(), String> {
    check_channel(channel)?;
    launch(&["channel", "set", channel])
}

pub fn log_tail(max_lines: usize) -> String {
    std::fs::read(LOG_FILE).map(|b| tail(&clean_log(&String::from_utf8_lossy(&b)), max_lines)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_ignores_the_up_to_date_line() {
        assert!(parse_pending("Omarchy is up to date\n").is_empty());
        assert_eq!(parse_pending("omarchy 4.6.0-1 -> 4.6.1-1\n\n"), ["omarchy 4.6.0-1 -> 4.6.1-1"]);
    }

    #[test]
    fn only_safe_channels() {
        assert!(check_channel("stable").is_ok());
        assert!(check_channel("dev").is_err());
        assert!(check_channel("stable; reboot").is_err());
    }

    #[test]
    fn cleans_terminal_output() {
        assert_eq!(clean_log("\x1b[32mok\x1b[0m done\n"), "ok done\n");
        assert_eq!(clean_log("50%\r100%\nnext\r\n"), "100%\nnext\n");
        assert_eq!(clean_log("\x1b]0;title\x07text"), "text");
        assert_eq!(tail("a\nb\nc\nd", 2), "c\nd");
    }
}
