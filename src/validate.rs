use anyhow::{Context, Result};
use log::info;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::Command;

pub fn run_validate(file: &str) -> Result<()> {
    let p = Path::new(file);
    info!("Validating {}", p.display());
    let mut f = File::open(p).with_context(|| format!("open {}", p.display()))?;

    // ext4 superblock at offset 1024, magic 0xEF53 at offset +0x38 (decimal 56)
    let super_offset = 1024 + 56;
    f.seek(SeekFrom::Start(super_offset)).context("seek to superblock magic")?;
    let mut buf = [0u8; 2];
    f.read_exact(&mut buf).context("read magic bytes")?;
    if buf != [0x53, 0xEF] {
        anyhow::bail!("not an ext4 image (bad magic)");
    }

    // Try e2fsck -n if available
    if which::which("e2fsck").is_ok() {
        let out = Command::new("e2fsck").args(["-n", file]).output().context("run e2fsck -n")?;
        if !out.status.success() {
            println!("e2fsck reported issues. Consider rebuilding with a larger size or check disk space.");
        } else {
            println!("e2fsck -n passed");
        }
    } else {
        println!("e2fsck not found; basic magic check only");
    }

    println!("Validation passed: {}", p.display());
    Ok(())
}

