//! Plan -> confirm -> snapshot -> atomic write, with history and drift detection.

use crate::version::Support;
use crate::{atomic, diff, Error, Paths, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A computed change. Building a plan never writes anything (dry run).
#[derive(Debug, Clone)]
pub struct Plan {
    pub target: PathBuf,
    /// File content when the plan was made (`None` = file did not exist).
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
    /// Permission bits for a newly created file; an existing file keeps its own.
    pub mode: Option<u32>,
    pub label: String,
}

impl Plan {
    pub fn is_noop(&self) -> bool {
        self.before.as_deref() == Some(self.after.as_slice())
    }
    pub fn diff(&self) -> String {
        let name = self.target.file_name().and_then(|n| n.to_str()).unwrap_or("file");
        diff::unified(self.before.as_deref().unwrap_or(&[]), &self.after, name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriftPolicy {
    /// Fail with `Error::Drift` when the file was edited outside the hub.
    Refuse,
    /// The user explicitly chose to overwrite the external change.
    Overwrite,
}

#[derive(Debug, Clone)]
pub struct Applied {
    pub snapshot_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub created_unix_ms: u128,
    pub label: String,
    pub paths: Vec<PathBuf>,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    id: String,
    created_unix_ms: u128,
    label: String,
    files: Vec<FileRec>,
}

#[derive(Serialize, Deserialize)]
struct FileRec {
    path: PathBuf,
    existed: bool,
    stored: Option<String>,
    mode: Option<u32>,
}

pub struct Hub {
    paths: Paths,
    support: Support,
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn read_opt(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::io(path, e)),
    }
}

impl Hub {
    pub fn new(paths: Paths, support: Support) -> Self {
        Self { paths, support }
    }
    pub fn paths(&self) -> &Paths {
        &self.paths
    }
    pub fn support(&self) -> &Support {
        &self.support
    }

    /// For commands that change the system through an Omarchy CLI instead of a file write
    /// (default apps, theme switch, update): refused on anything but a supported Omarchy 4.
    pub fn require_writable(&self) -> Result<()> {
        self.gate()
    }

    fn gate(&self) -> Result<()> {
        match &self.support {
            Support::Supported { .. } => Ok(()),
            Support::Unsupported { reason } => Err(Error::WritesDisabled(reason.clone())),
        }
    }

    // ---- last-written hashes (drift detection) ----

    fn load_hashes(&self) -> Result<BTreeMap<String, String>> {
        let f = self.paths.last_written_file();
        match read_opt(&f)? {
            None => Ok(BTreeMap::new()),
            Some(b) => serde_json::from_slice(&b).map_err(|source| Error::Json { path: f, source }),
        }
    }

    fn save_hashes(&self, map: &BTreeMap<String, String>) -> Result<()> {
        let f = self.paths.last_written_file();
        let mut bytes = serde_json::to_vec_pretty(map).map_err(|source| Error::Json { path: f.clone(), source })?;
        bytes.push(b'\n');
        atomic::write_atomic(&self.paths, &f, &bytes, Some(0o600))
    }

    fn record(&self, target: &Path, content: Option<&[u8]>) -> Result<()> {
        let mut map = self.load_hashes()?;
        let key = target.to_string_lossy().into_owned();
        match content {
            Some(b) => map.insert(key, sha(b)),
            None => map.remove(&key),
        };
        self.save_hashes(&map)
    }

    /// True when the file differs from what the hub last wrote.
    pub fn is_drifted(&self, target: &Path) -> Result<bool> {
        let map = self.load_hashes()?;
        let Some(recorded) = map.get(target.to_string_lossy().as_ref()) else {
            return Ok(false);
        };
        Ok(read_opt(target)?.map(|b| sha(&b)).as_deref() != Some(recorded.as_str()))
    }

    /// "Take over the external change": treat the file's current content as the baseline.
    pub fn adopt_external(&self, target: &Path) -> Result<()> {
        let cur = read_opt(target)?;
        self.record(target, cur.as_deref())
    }

    fn check_drift(&self, target: &Path, policy: DriftPolicy) -> Result<()> {
        if policy == DriftPolicy::Refuse && self.is_drifted(target)? {
            return Err(Error::Drift { path: target.to_path_buf() });
        }
        Ok(())
    }

    // ---- history ----

    fn new_snapshot_id(&self) -> String {
        let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let base = format_timestamp(ms);
        let mut id = base.clone();
        let mut n = 1;
        while self.paths.history_dir().join(&id).exists() {
            id = format!("{base}-{n}");
            n += 1;
        }
        id
    }

    fn snapshot(&self, label: &str, targets: &[&Path]) -> Result<String> {
        let id = self.new_snapshot_id();
        let dir = self.paths.history_dir().join(&id);
        let mut files = Vec::new();
        for (i, t) in targets.iter().enumerate() {
            match read_opt(t)? {
                Some(bytes) => {
                    let stored = format!("files/{i}");
                    atomic::write_atomic(&self.paths, &dir.join(&stored), &bytes, Some(0o600))?;
                    files.push(FileRec { path: t.to_path_buf(), existed: true, stored: Some(stored), mode: atomic::mode_of(t) });
                }
                None => files.push(FileRec { path: t.to_path_buf(), existed: false, stored: None, mode: None }),
            }
        }
        let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let manifest = Manifest { id: id.clone(), created_unix_ms: ms, label: label.to_string(), files };
        let mf = dir.join("manifest.json");
        let bytes = serde_json::to_vec_pretty(&manifest).map_err(|source| Error::Json { path: mf.clone(), source })?;
        atomic::write_atomic(&self.paths, &mf, &bytes, Some(0o600))?;
        Ok(id)
    }

    fn read_manifest(&self, id: &str) -> Result<Manifest> {
        if id.is_empty() || id.contains('/') || id.contains("..") {
            return Err(Error::HistoryNotFound(id.to_string()));
        }
        let mf = self.paths.history_dir().join(id).join("manifest.json");
        let bytes = read_opt(&mf)?.ok_or_else(|| Error::HistoryNotFound(id.to_string()))?;
        serde_json::from_slice(&bytes).map_err(|_| Error::HistoryCorrupt(id.to_string()))
    }

    /// Newest first.
    pub fn history(&self) -> Result<Vec<HistoryEntry>> {
        let dir = self.paths.history_dir();
        let rd = match fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(Error::io(dir, e)),
        };
        let mut out = Vec::new();
        for entry in rd.flatten() {
            let id = entry.file_name().to_string_lossy().into_owned();
            if let Ok(m) = self.read_manifest(&id) {
                out.push(HistoryEntry { id: m.id, created_unix_ms: m.created_unix_ms, label: m.label, paths: m.files.into_iter().map(|f| f.path).collect() });
            }
        }
        out.sort_by(|a, b| b.id.cmp(&a.id));
        Ok(out)
    }

    // ---- apply / restore ----

    /// Snapshot, then write atomically. A no-op plan writes nothing.
    pub fn apply(&self, plan: &Plan, policy: DriftPolicy) -> Result<Applied> {
        self.gate()?;
        if !self.paths.is_writable_target(&plan.target) {
            return Err(Error::WritePathDenied(plan.target.clone()));
        }
        let current = read_opt(&plan.target)?;
        if current != plan.before {
            return Err(Error::Stale { path: plan.target.clone() });
        }
        if plan.is_noop() {
            return Ok(Applied { snapshot_id: None });
        }
        self.check_drift(&plan.target, policy)?;
        let id = self.snapshot(&plan.label, &[plan.target.as_path()])?;
        let mode = atomic::mode_of(&plan.target).or(plan.mode);
        atomic::write_atomic(&self.paths, &plan.target, &plan.after, mode)?;
        self.record(&plan.target, Some(&plan.after))?;
        Ok(Applied { snapshot_id: Some(id) })
    }

    /// Write several new files as one history entry (used to clone a theme). Every target
    /// must be absent or unchanged since planned; nothing is written if any check fails.
    pub fn apply_all(&self, label: &str, plans: &[Plan], policy: DriftPolicy) -> Result<Option<String>> {
        self.gate()?;
        for p in plans {
            if !self.paths.is_writable_target(&p.target) {
                return Err(Error::WritePathDenied(p.target.clone()));
            }
            if read_opt(&p.target)? != p.before {
                return Err(Error::Stale { path: p.target.clone() });
            }
            self.check_drift(&p.target, policy)?;
        }
        let todo: Vec<&Plan> = plans.iter().filter(|p| !p.is_noop()).collect();
        if todo.is_empty() {
            return Ok(None);
        }
        let targets: Vec<&Path> = todo.iter().map(|p| p.target.as_path()).collect();
        let id = self.snapshot(label, &targets)?;
        for p in todo {
            let mode = atomic::mode_of(&p.target).or(p.mode);
            atomic::write_atomic(&self.paths, &p.target, &p.after, mode)?;
            self.record(&p.target, Some(&p.after))?;
        }
        Ok(Some(id))
    }

    /// Run `change`, which edits `target` itself (an Omarchy CLI call). The state before
    /// is snapshotted so it shows up in history, and the result becomes the new baseline,
    /// so the hub does not report its own CLI call as an outside edit. An external edit
    /// made earlier is refused the same way as in `apply`. Nothing is kept when the file
    /// did not change or the call failed.
    pub fn with_external_change<F>(&self, target: &Path, label: &str, change: F) -> Result<Option<String>>
    where
        F: FnOnce() -> std::result::Result<(), String>,
    {
        self.gate()?;
        if !self.paths.is_writable_target(target) {
            return Err(Error::WritePathDenied(target.to_path_buf()));
        }
        self.check_drift(target, DriftPolicy::Refuse)?;
        let before = read_opt(target)?;
        let id = self.snapshot(label, &[target])?;
        let drop_snapshot = |hub: &Self| {
            let _ = fs::remove_dir_all(hub.paths.history_dir().join(&id));
        };
        if let Err(msg) = change() {
            drop_snapshot(self);
            return Err(Error::Invalid(msg));
        }
        let after = read_opt(target)?;
        if after == before {
            drop_snapshot(self);
            return Ok(None);
        }
        self.record(target, after.as_deref())?;
        Ok(Some(id))
    }

    /// Put every file of a history entry back byte for byte. The state before the
    /// restore is itself snapshotted, so a restore can be undone.
    pub fn restore(&self, id: &str, policy: DriftPolicy) -> Result<Vec<PathBuf>> {
        self.gate()?;
        let m = self.read_manifest(id)?;
        for f in &m.files {
            if !self.paths.is_writable_target(&f.path) {
                return Err(Error::WritePathDenied(f.path.clone()));
            }
            self.check_drift(&f.path, policy)?;
        }
        let targets: Vec<&Path> = m.files.iter().map(|f| f.path.as_path()).collect();
        self.snapshot(&format!("before restoring {id}"), &targets)?;
        let dir = self.paths.history_dir().join(id);
        let mut done = Vec::new();
        for f in &m.files {
            if f.existed {
                let stored = f.stored.as_ref().ok_or_else(|| Error::HistoryCorrupt(id.to_string()))?;
                let bytes = read_opt(&dir.join(stored))?.ok_or_else(|| Error::HistoryCorrupt(id.to_string()))?;
                atomic::write_atomic(&self.paths, &f.path, &bytes, f.mode)?;
                self.record(&f.path, Some(&bytes))?;
            } else {
                atomic::remove(&self.paths, &f.path)?;
                self.record(&f.path, None)?;
            }
            done.push(f.path.clone());
        }
        Ok(done)
    }
}

/// `YYYYMMDD-HHMMSS-mmm` (UTC), sortable as a string.
fn format_timestamp(ms: u128) -> String {
    let secs = (ms / 1000) as i64;
    let millis = (ms % 1000) as u32;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // civil_from_days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}-{millis:03}", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::format_timestamp;
    #[test]
    fn timestamp_format() {
        assert_eq!(format_timestamp(0), "19700101-000000-000");
        assert_eq!(format_timestamp(1_796_000_000_123), "20261130-005320-123");
    }
}
