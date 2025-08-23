use anyhow::{bail, Result};
use std::path::{Component, Path, PathBuf};

/// Compute a safe target path inside `root` for `entry_path`.
/// Reject absolute paths and any traversal outside root.
pub fn safe_target(entry_path: &Path, root: &Path) -> Result<PathBuf> {
    if entry_path.is_absolute() {
        bail!("absolute paths are not allowed: {}", entry_path.display());
    }
    let mut out = PathBuf::from(root);
    for comp in entry_path.components() {
        match comp {
            Component::Prefix(_) | Component::RootDir => bail!("invalid path component"),
            Component::CurDir => {}
            Component::ParentDir => bail!("path traversal outside root: {}", entry_path.display()),
            Component::Normal(x) => {
                if x.is_empty() {
                    bail!("empty path component");
                }
                out.push(x)
            }
        }
    }
    Ok(out)
}

/// Validate a symlink or hardlink target lexically stays within root.
pub fn validate_link(target: &Path, root: &Path, link_parent: &Path) -> Result<()> {
    // For absolute targets, interpret as within rootfs.
    // For relative targets, interpret relative to the link's parent directory.
    let resolved = if target.is_absolute() {
        let t = target.strip_prefix("/").unwrap_or(target);
        normalize(&root.join(t))?
    } else {
        normalize(&link_parent.join(target))?
    };
    let root_norm = normalize(root)?;
    if !resolved.starts_with(&root_norm) {
        bail!("link escapes rootfs: {}", target.display());
    }
    Ok(())
}

fn normalize(p: &Path) -> Result<PathBuf> {
    let mut out = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::Prefix(_) | Component::RootDir => out.push("/"),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    // underflow means it would escape
                    bail!("normalized path escapes root: {}", p.display());
                }
            }
            Component::Normal(x) => out.push(x),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn rejects_absolute() {
        let root = PathBuf::from("/rootfs");
        assert!(safe_target(Path::new("/etc/passwd"), &root).is_err());
    }

    #[test]
    fn rejects_parent() {
        let root = PathBuf::from("/rootfs");
        assert!(safe_target(Path::new("../../x"), &root).is_err());
    }

    #[test]
    fn accepts_normal() {
        let root = PathBuf::from("/rootfs");
        let p = safe_target(Path::new("etc/passwd"), &root).unwrap();
        assert!(p.starts_with("/rootfs/etc/passwd"));
    }
}
