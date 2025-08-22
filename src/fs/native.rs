use anyhow::{bail, Context, Result};
use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug)]
pub struct NativeBuilder;

impl NativeBuilder {
    pub fn detect() -> Result<Self> {
        for bin in ["mkfs.ext4", "resize2fs", "rsync"] {
            if which::which(bin).is_err() {
                anyhow::bail!("Missing required binary: {}", bin);
            }
        }
        Ok(Self)
    }

    pub fn create_ext4(&self, _rootfs: &Path, output: &Path, size_mb: u64) -> Result<()> {
        // Create sparse file
        let out = output;
        // fall back to dd to create sparse file via truncate
        let status = Command::new("truncate")
            .args(["-s", &format!("{}M", size_mb)])
            .arg(out)
            .status()
            .context("create sparse file with truncate")?;
        if !status.success() {
            bail!("failed to create sparse file with truncate");
        }

        // mkfs.ext4 minimal
        let status = Command::new("mkfs.ext4")
            .args(["-F", out.to_str().unwrap_or("")])
            .status()
            .context("mkfs.ext4 failed")?;
        if !status.success() {
            bail!("mkfs.ext4 returned non-zero status");
        }

        // Mount loop device - this requires root; keep simple in v0.1 and error if not supported.
        // We keep native implementation minimal; in many environments ContainerBuilder is preferred.
        bail!("Native builder mount/rsync not implemented in this environment. Use --docker");
    }
}
