use anyhow::{anyhow, Result};
use std::path::Path;

use super::container::ContainerBuilder;

pub enum BuilderKind {
    Container(ContainerBuilder),
}

impl BuilderKind {
    pub fn detect(_prefer_container: bool) -> Result<Self> {
        if let Ok(c) = ContainerBuilder::detect() {
            return Ok(Self::Container(c));
        }
        Err(anyhow!(
            "No ext4 builder available. Docker is required for ext4 creation."
        ))
    }

    pub fn create_ext4(&self, rootfs: &Path, output: &Path, size_mb: u64) -> Result<()> {
        match self {
            BuilderKind::Container(c) => c.create_ext4(rootfs, output, size_mb),
        }
    }
}
