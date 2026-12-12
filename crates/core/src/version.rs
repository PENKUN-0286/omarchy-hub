//! Omarchy 4 gate (SPEC rule 7). `/usr/share/omarchy/version` is stale on real
//! machines, so the version comes from the package manager.

use crate::paths::cmd;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Support {
    Supported { version: String },
    Unsupported { reason: String },
}

impl Support {
    pub fn is_supported(&self) -> bool {
        matches!(self, Support::Supported { .. })
    }
}

/// Parse the output of `pacman -Q omarchy`, e.g. `omarchy 4.6.0-1`.
pub fn from_pacman_output(out: &str) -> Support {
    let version = out.split_whitespace().nth(1).unwrap_or("").trim();
    from_version(version)
}

pub fn from_version(version: &str) -> Support {
    let major = version.split(|c: char| !c.is_ascii_digit()).next().and_then(|m| m.parse::<u32>().ok());
    match major {
        Some(4) => Support::Supported { version: version.to_string() },
        Some(m) => Support::Unsupported { reason: format!("Omarchy {m}.x is not supported (version {version})") },
        None => Support::Unsupported { reason: format!("could not read the Omarchy version: {version:?}") },
    }
}

/// Run `pacman -Q omarchy` (a read-only query).
pub fn detect() -> Support {
    match std::process::Command::new(cmd::PACMAN).args(["-Q", cmd::OMARCHY_PACKAGE]).output() {
        Ok(o) if o.status.success() => from_pacman_output(&String::from_utf8_lossy(&o.stdout)),
        Ok(_) => Support::Unsupported { reason: "the omarchy package is not installed".into() },
        Err(e) => Support::Unsupported { reason: format!("could not run pacman: {e}") },
    }
}
