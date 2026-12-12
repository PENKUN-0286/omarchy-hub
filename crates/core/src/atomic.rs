//! The single choke point for every file write in the hub.
//! Nothing else in the workspace may call `std::fs::write`/`rename` on user data.

use crate::{Error, Paths, Result};
use std::fs;
use std::io::Write;
use std::path::Path;

/// Write `bytes` to `target` via tmp file + rename. Refuses any path outside
/// `Paths::writable_roots()` (so `/usr` and `/etc` can never be written).
pub fn write_atomic(paths: &Paths, target: &Path, bytes: &[u8], mode: Option<u32>) -> Result<()> {
    if !paths.is_writable_target(target) {
        return Err(Error::WritePathDenied(target.to_path_buf()));
    }
    let dir = target.parent().ok_or_else(|| Error::WritePathDenied(target.to_path_buf()))?;
    fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;

    let name = target.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = dir.join(format!(".{name}.hub-tmp.{}", std::process::id()));
    let result = (|| -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Some(m) = mode {
                f.set_permissions(fs::Permissions::from_mode(m))?;
            }
        }
        drop(f);
        fs::rename(&tmp, target)
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(Error::io(target, e));
    }
    Ok(())
}

/// Remove a file the hub previously created (used when restoring "file did not exist").
pub fn remove(paths: &Paths, target: &Path) -> Result<()> {
    if !paths.is_writable_target(target) {
        return Err(Error::WritePathDenied(target.to_path_buf()));
    }
    match fs::remove_file(target) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(Error::io(target, e)),
    }
    // A clone creates a folder; undoing it must not leave an empty folder behind (the
    // Omarchy CLI would list it as a theme). Only folders inside a writable area, and
    // never one of the area roots themselves; `remove_dir` refuses a non-empty folder.
    let mut dir = target.parent();
    while let Some(d) = dir {
        if paths.is_area_root(d) || !paths.is_writable_target(d) || fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
    Ok(())
}

/// Unix permission bits of an existing file.
pub fn mode_of(path: &Path) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path).ok().map(|m| m.permissions().mode() & 0o7777)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}
