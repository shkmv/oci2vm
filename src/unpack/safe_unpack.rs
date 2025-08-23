use std::fs;
use std::io::Cursor;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use anyhow::{bail, Context, Result};
use flate2::read::GzDecoder;
use log::info;
use tar::{Archive, EntryType};

use super::path_validate::{safe_target, validate_link};
use super::whiteout::{is_whiteout, process_whiteout};
use crate::oci::manifest::OciImage;

pub struct Limits {
    pub max_bytes: u64,
    pub max_files: u64,
    pub preserve_suid: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 2 * 1024 * 1024 * 1024,
            max_files: 200_000,
            preserve_suid: false,
        }
    }
}

pub fn unpack(image: &OciImage, root: &Path, limits: Limits) -> Result<()> {
    fs::create_dir_all(root).context("create rootfs directory")?;
    let mut total_bytes: u64 = 0;
    let mut total_files: u64 = 0;

    for (idx, layer) in image.layers.iter().enumerate() {
        info!("Applying layer {} ({})", idx + 1, layer.path_in_tar);

        // Check if layer data is gzip-compressed (magic bytes: 0x1f, 0x8b)
        let is_gzipped = layer.bytes.len() >= 2 && layer.bytes[0] == 0x1f && layer.bytes[1] == 0x8b;

        let mut ar = if is_gzipped {
            let cursor = Cursor::new(&layer.bytes);
            let decoder = GzDecoder::new(cursor);
            Archive::new(Box::new(decoder) as Box<dyn std::io::Read>)
        } else {
            let cursor = Cursor::new(&layer.bytes);
            Archive::new(Box::new(cursor) as Box<dyn std::io::Read>)
        };
        ar.set_overwrite(true);
        ar.set_preserve_mtime(true);

        // Two-pass extraction: first pass for everything except hardlinks
        let mut hardlinks = Vec::new();

        for entry in ar.entries().context("iterate layer entries")? {
            let mut entry = entry.context("read layer entry")?;

            let entry_path = entry.path().context("entry path")?.into_owned();
            let entry_type = entry.header().entry_type();
            let size = entry.header().size().unwrap_or(0);
            total_bytes = total_bytes.saturating_add(size);
            if total_bytes > limits.max_bytes {
                bail!("extracted size exceeds limit");
            }

            if is_whiteout(&entry_path) {
                let target = safe_target(&entry_path, root)?;
                process_whiteout(&target, root)?;
                continue;
            }

            let target = safe_target(&entry_path, root)?;
            match entry_type {
                EntryType::Block | EntryType::Char | EntryType::Fifo => {
                    // Skip device nodes and FIFOs
                    continue;
                }
                EntryType::Link => {
                    // Defer hardlinks to second pass
                    let link_target = entry
                        .link_name()
                        .context("hardlink target")?
                        .ok_or_else(|| anyhow::anyhow!("missing hardlink target"))?;
                    validate_link(&link_target, root, target.parent().unwrap_or(root))?;
                    hardlinks.push((target, link_target.into_owned()));
                    continue;
                }
                EntryType::Symlink => {
                    let link_target = entry
                        .link_name()
                        .context("symlink target")?
                        .ok_or_else(|| anyhow::anyhow!("missing symlink target"))?;
                    validate_link(&link_target, root, target.parent().unwrap_or(root))?;
                    // Ensure parent directory exists for symlink
                    if let Some(parent) = target.parent() {
                        fs::create_dir_all(parent).with_context(|| {
                            format!("create parent dir for symlink {}", target.display())
                        })?;
                    }
                    entry
                        .unpack(&target)
                        .with_context(|| format!("unpack symlink to {}", target.display()))?;
                }
                _ => {
                    // Dir or regular file
                    entry
                        .unpack(&target)
                        .with_context(|| format!("unpack {}", target.display()))?;
                    if entry_type.is_file() && !limits.preserve_suid {
                        let meta = fs::metadata(&target).ok();
                        if let Some(m) = meta {
                            let mut perm = m.permissions();
                            let mode = perm.mode() & !(libc::S_ISUID as u32 | libc::S_ISGID as u32);
                            perm.set_mode(mode);
                            let _ = fs::set_permissions(&target, perm);
                        }
                    }
                }
            }

            total_files += 1;
            if total_files > limits.max_files {
                bail!("file count exceeds limit");
            }
        }

        // Second pass: create hardlinks now that all files exist
        for (target, link_target) in hardlinks {
            // Resolve link target relative to root
            let source = if link_target.is_absolute() {
                root.join(link_target.strip_prefix("/").unwrap_or(&link_target))
            } else {
                root.join(&link_target)
            };

            // Ensure parent directory exists for hardlink
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).with_context(|| {
                    format!("create parent dir for hardlink {}", target.display())
                })?;
            }

            // Create hardlink using std::fs
            std::fs::hard_link(&source, &target).with_context(|| {
                format!(
                    "create hardlink from {} to {}",
                    source.display(),
                    target.display()
                )
            })?;

            total_files += 1;
            if total_files > limits.max_files {
                bail!("file count exceeds limit");
            }
        }
    }
    Ok(())
}
