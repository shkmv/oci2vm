use std::fs::File;
use std::io::Read;
use std::process::Command;

use anyhow::{bail, Context, Result};
use log::info;
use tar::Archive;
use tempfile::tempdir;

use crate::oci::image_ref::ImageRef;
use crate::oci::manifest::{DockerManifestEntry, ImageConfig, Layer, OciImage};

pub fn fetch(image: &ImageRef) -> Result<OciImage> {
    info!("Pulling image {} for {}", image, image.platform);
    // docker pull --platform
    let status = Command::new("docker")
        .args(["pull", "--platform", &image.platform, &image.to_full()])
        .status()
        .context("Failed to execute docker; is it installed and on PATH?")?;
    if !status.success() {
        bail!("docker pull failed. Try 'docker login' or check the tag");
    }

    info!("Saving image tar");
    let tmp = tempdir().context("create temp dir for docker save")?;
    let tar_path = tmp.path().join("image.tar");
    let status = Command::new("docker")
        .args(["save", "-o"])
        .arg(&tar_path)
        .arg(image.to_full())
        .status()
        .context("Failed to execute docker save")?;
    if !status.success() {
        bail!("docker save failed. Ensure the image exists locally");
    }

    // Open the tar and parse manifest.json
    let file = File::open(&tar_path).context("open docker save tar")?;
    let mut archive = Archive::new(file);

    let mut manifest_bytes = Vec::new();

    for entry in archive.entries().context("iterate tar entries")? {
        let mut entry = entry.context("read tar entry")?;
        let path = entry
            .path()
            .ok()
            .and_then(|p| p.into_owned().to_str().map(|s| s.to_string()));
        if let Some(p) = path {
            if p == "manifest.json" {
                entry
                    .read_to_end(&mut manifest_bytes)
                    .context("read manifest.json")?;
                break;
            }
        }
    }

    if manifest_bytes.is_empty() {
        bail!("manifest.json not found in docker save output");
    }

    let entries: Vec<DockerManifestEntry> =
        serde_json::from_slice(&manifest_bytes).context("parse manifest.json from docker save")?;
    let first = entries
        .first()
        .ok_or_else(|| anyhow::anyhow!("empty manifest.json"))?;
    let config_path = first.config.clone();
    let layers = first.layers.clone();

    // Reopen archive to extract config and layer tar blobs in order
    let file = File::open(&tar_path).context("reopen docker save tar")?;
    let mut archive = Archive::new(file);

    let mut config_bytes = Vec::new();
    let mut layer_map: Vec<(String, Vec<u8>)> = Vec::with_capacity(layers.len());

    for entry in archive
        .entries()
        .context("iterate tar entries for payload")?
    {
        let mut entry = entry.context("read tar entry")?;
        let path = entry
            .path()
            .ok()
            .and_then(|p| p.into_owned().to_str().map(|s| s.to_string()));
        if let Some(p) = path {
            if p == config_path {
                entry
                    .read_to_end(&mut config_bytes)
                    .context("read config json")?;
            } else if layers.iter().any(|l| l == &p) {
                let mut buf = Vec::new();
                entry
                    .read_to_end(&mut buf)
                    .with_context(|| format!("read layer {p}"))?;
                layer_map.push((p, buf));
            }
        }
    }

    if config_bytes.is_empty() {
        bail!("config JSON '{}' not found in tar", config_path);
    }

    // Deserialize ImageConfig
    let config: ImageConfig =
        serde_json::from_slice(&config_bytes).context("parse docker image config JSON")?;

    // Order layers as in manifest
    let mut out_layers: Vec<Layer> = Vec::with_capacity(layers.len());
    for lp in layers.iter() {
        if let Some((_, bytes)) = layer_map.iter().find(|(p, _)| p == lp) {
            out_layers.push(Layer {
                path_in_tar: lp.clone(),
                bytes: bytes.clone(),
            });
        } else {
            bail!("Layer '{}' listed in manifest missing from tar", lp);
        }
    }

    Ok(OciImage {
        config,
        layers: out_layers,
    })
}
