use anyhow::{anyhow, Result};
use std::path::Path;

use super::{container::ContainerBuilder, native::NativeBuilder};

pub trait Ext4Builder {
    fn create_ext4(&self, rootfs: &Path, output: &Path, size_mb: u64) -> Result<()>;
}

pub enum BuilderKind {
    Native(NativeBuilder),
    Container(ContainerBuilder),
}

impl BuilderKind {
    pub fn detect(prefer_container: bool) -> Result<Self> {
        if prefer_container {
            if let Ok(c) = ContainerBuilder::detect() {
                return Ok(Self::Container(c));
            }
            if let Ok(n) = NativeBuilder::detect() {
                return Ok(Self::Native(n));
            }
        } else {
            if let Ok(n) = NativeBuilder::detect() {
                return Ok(Self::Native(n));
            }
            if let Ok(c) = ContainerBuilder::detect() {
                return Ok(Self::Container(c));
            }
        }
        Err(anyhow!(
            "No ext4 builder available. Install e2fsprogs/rsync or enable Docker."
        ))
    }

    pub fn create_ext4(&self, rootfs: &Path, output: &Path, size_mb: u64) -> Result<()> {
        match self {
            BuilderKind::Native(n) => n.create_ext4(rootfs, output, size_mb),
            BuilderKind::Container(c) => c.create_ext4(rootfs, output, size_mb),
        }
    }
}
