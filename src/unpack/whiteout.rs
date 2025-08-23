use anyhow::Result;
use log::trace;
use std::fs;
use std::path::Path;

/// Returns true if the path is a whiteout file
pub fn is_whiteout<P: AsRef<Path>>(path: P) -> bool {
    let p = path.as_ref();
    if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
        return name.starts_with(".wh.");
    }
    false
}

/// Process a whiteout entry at `path` within rootfs `root`.
/// Implements both .wh.<name> deletions and .wh..wh..opq opaque markers.
pub fn process_whiteout(path: &Path, root: &Path) -> Result<()> {
    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    if fname == ".wh..wh..opq" {
        // remove contents of the directory containing this entry
        let dir = path.parent().unwrap_or(root);
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let p = entry.path();
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                if name.starts_with(".wh.") {
                    continue;
                }
            }
            // Remove files and directories inside dir
            if p.is_dir() {
                fs::remove_dir_all(&p).ok();
            } else {
                fs::remove_file(&p).ok();
            }
        }
        return Ok(());
    }

    if let Some(stripped) = fname.strip_prefix(".wh.") {
        let target = path.parent().unwrap_or(root).join(stripped);
        trace!("whiteout delete: {}", target.display());
        if target.exists() {
            if target.is_dir() {
                let _ = fs::remove_dir_all(&target);
            } else {
                let _ = fs::remove_file(&target);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn whiteout_detect() {
        assert!(is_whiteout(".wh.test"));
        assert!(!is_whiteout("test"));
    }

    #[test]
    fn whiteout_delete_file() {
        let td = tempdir().unwrap();
        let f = td.path().join("a");
        fs::write(&f, b"x").unwrap();
        let wh = td.path().join(".wh.a");
        process_whiteout(&wh, td.path()).unwrap();
        assert!(!f.exists());
    }
}
