use anyhow::{bail, Context, Result};
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug)]
pub struct ContainerBuilder;

impl ContainerBuilder {
    pub fn detect() -> Result<Self> {
        if which::which("docker").is_err() {
            bail!("docker is not installed");
        }
        Ok(Self)
    }

    pub fn create_ext4(&self, rootfs: &Path, output: &Path, size_mb: u64) -> Result<()> {
        // Expect helper image capsulevm/oci2vm-builder:latest which contains create-ext4
        // We pass rootfs as read-only volume and output directory writable
        let out_dir: PathBuf = match output.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => env::current_dir().context("get current directory for output mount")?,
        };
        let out_dir = out_dir.canonicalize().unwrap_or(out_dir);
        let out_name = output
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| anyhow::anyhow!("invalid output name"))?;
        let in_dir = rootfs.canonicalize().unwrap_or(rootfs.to_path_buf());

        let host_in = in_dir.to_string_lossy().to_string();
        let host_out = out_dir.to_string_lossy().to_string();
        if host_in.is_empty() || host_out.is_empty() {
            bail!("resolved mount paths are empty; check input and output paths");
        }
        let vol_in = format!("{host_in}:/in:ro");
        let vol_out = format!("{host_out}:/out");

        let status = Command::new("docker")
            .arg("run")
            .arg("--rm")
            .arg("--privileged")
            .arg("-v")
            .arg(vol_in)
            .arg("-v")
            .arg(vol_out)
            .args([
                "capsulevm/oci2vm-builder:latest",
                "create-ext4",
                "/in",
                &format!("/out/{out_name}"),
                &size_mb.to_string(),
            ])
            .status()
            .context("failed to run docker builder image")?;
        if !status.success() {
            bail!("docker builder image failed");
        }
        if !output.exists() {
            bail!("expected output not found after builder run");
        }
        Ok(())
    }
}
