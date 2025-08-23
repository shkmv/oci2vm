use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use log::info;

use crate::fs::builder::BuilderKind;
use crate::init::minimal::{write_container_json, write_minimal_init};
use crate::oci::fetch::fetch;
use crate::oci::image_ref::ImageRef;
use crate::unpack::safe_unpack::{self, Limits};

pub fn run_convert(image: &str, output: &str, size: &str) -> Result<()> {
    info!("Convert start: {image} -> {output}");

    let img_ref = ImageRef::parse(image, "linux/amd64")?;
    let oci = fetch(&img_ref)?;

    let tmp = tempfile::tempdir().context("create temp dir for rootfs")?;
    let root = tmp.path().join("rootfs");
    std::fs::create_dir_all(&root).context("create rootfs")?;

    let limits = Limits::default();
    safe_unpack::unpack(&oci, &root, limits)?;

    write_minimal_init(&root)?;
    write_container_json(&root, &oci.config.config)?;

    let size_mb = parse_size_mb(size, &root).context("determine output size")?;
    let builder = BuilderKind::detect(false)?;
    let out = PathBuf::from(output);
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    builder.create_ext4(&root, &out, size_mb)?;

    info!("Convert complete -> {}", out.display());
    Ok(())
}

fn parse_size_mb(s: &str, root: &Path) -> Result<u64> {
    if s == "auto" {
        let used = dir_size(root)? as u64;
        let headroom = 256 * 1024 * 1024u64;
        let total = used + headroom;
        Ok(total.div_ceil(1024 * 1024))
    } else {
        parse_human_size_to_mb(s)
    }
}

fn dir_size(path: &Path) -> Result<u64> {
    let mut total = 0u64;
    for entry in walkdir::WalkDir::new(path) {
        let entry = entry?;
        if entry.file_type().is_file() {
            total = total.saturating_add(entry.metadata()?.len());
        }
    }
    Ok(total)
}

fn parse_human_size_to_mb(s: &str) -> Result<u64> {
    let s = s.trim().to_ascii_lowercase();
    if let Some(num) = s.strip_suffix('g') {
        return Ok(num.parse::<u64>()? * 1024);
    }
    if let Some(num) = s.strip_suffix('m') {
        return Ok(num.parse::<u64>()?);
    }
    // plain MB number
    Ok(s.parse::<u64>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_sizes() {
        assert_eq!(parse_human_size_to_mb("1G").unwrap(), 1024);
        assert_eq!(parse_human_size_to_mb("500M").unwrap(), 500);
        assert_eq!(parse_human_size_to_mb("256").unwrap(), 256);
    }
}
