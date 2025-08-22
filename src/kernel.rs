use std::fs;
// Remove unused imports
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};
use log::info;

pub struct KernelManager {
    kernels_dir: PathBuf,
}

impl KernelManager {
    pub fn new() -> Result<Self> {
        let home = std::env::var("HOME").context("HOME environment variable not set")?;
        let kernels_dir = PathBuf::from(home).join(".oci2vm").join("kernels");
        fs::create_dir_all(&kernels_dir).context("create kernels directory")?;
        Ok(Self { kernels_dir })
    }

    pub fn download_kernel(&self, kernel_type: KernelType) -> Result<PathBuf> {
        let (url, filename) = match kernel_type {
            KernelType::Boot2Docker => {
                // Copy system kernel and provide guidance
                let system_kernel = Path::new("/boot/vmlinuz-linux");
                if system_kernel.exists() {
                    let kernel_path = self.kernels_dir.join("system-vmlinuz");
                    std::fs::copy(system_kernel, &kernel_path)
                        .context("copy system kernel")?;
                    println!("✓ Copied system kernel: {}", kernel_path.display());
                    println!("  Note: Modern kernels may need initramfs for proper ext4 support");
                    return Ok(kernel_path);
                } else {
                    anyhow::bail!("System kernel not found at /boot/vmlinuz-linux.\n\nTo use QEMU boot:\n1. Copy a compatible Linux kernel to ~/.oci2vm/kernels/\n2. Or use a different virtualization platform like Firecracker");
                }
            },
            KernelType::Firecracker => (
                "https://s3.amazonaws.com/spec.ccfc.min/img/quickstart_guide/x86_64/kernels/vmlinux.bin",
                "firecracker-vmlinux.bin"
            ),
        };

        let kernel_path = self.kernels_dir.join(filename);
        
        if kernel_path.exists() {
            info!("Kernel already exists: {}", kernel_path.display());
            return Ok(kernel_path);
        }

        info!("Downloading kernel from: {}", url);
        self.download_file(url, &kernel_path)?;
        info!("Downloaded kernel to: {}", kernel_path.display());
        
        Ok(kernel_path)
    }

    pub fn list_kernels(&self) -> Result<Vec<(String, PathBuf)>> {
        let mut kernels = Vec::new();
        
        if let Ok(entries) = fs::read_dir(&self.kernels_dir) {
            for entry in entries {
                let entry = entry?;
                let path = entry.path();
                if path.is_file() {
                    if let Some(filename) = path.file_name() {
                        kernels.push((filename.to_string_lossy().to_string(), path));
                    }
                }
            }
        }
        
        Ok(kernels)
    }

    pub fn get_kernel(&self, name: &str) -> Option<PathBuf> {
        let kernel_path = self.kernels_dir.join(name);
        if kernel_path.exists() {
            Some(kernel_path)
        } else {
            None
        }
    }

    pub fn get_default_kernel(&self) -> Result<PathBuf> {
        // Try system kernel first
        if let Some(path) = self.get_kernel("system-vmlinuz") {
            return Ok(path);
        }
        
        // Try Firecracker kernel (won't work with QEMU but better than nothing)
        if let Some(path) = self.get_kernel("firecracker-vmlinux.bin") {
            println!("⚠️  Found Firecracker kernel, but it's incompatible with QEMU.");
            println!("   For QEMU boot, run: oci2vm kernel download boot2docker");
            anyhow::bail!("Incompatible kernel found. Use boot2docker kernel for QEMU.")
        }
        
        // Try to get system kernel
        println!("No compatible kernel found. Attempting to use system kernel...");
        self.download_kernel(KernelType::Boot2Docker)
    }

    fn download_file(&self, url: &str, output_path: &Path) -> Result<()> {
        let mut cmd = Command::new("curl");
        cmd.args(["-L", "-f", "-o"])
            .arg(output_path)
            .arg(url);

        let status = cmd.status().context("Failed to execute curl. Is it installed?")?;
        if !status.success() {
            anyhow::bail!("curl failed to download {}", url);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub enum KernelType {
    Boot2Docker,
    Firecracker,
}

impl std::str::FromStr for KernelType {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        match s.to_lowercase().as_str() {
            "boot2docker" | "qemu" => Ok(KernelType::Boot2Docker),
            "firecracker" | "fc" => Ok(KernelType::Firecracker),
            _ => anyhow::bail!("Unknown kernel type: {}. Use 'boot2docker' or 'firecracker'", s),
        }
    }
}

pub fn run_kernel_download(kernel_type: &str) -> Result<()> {
    let manager = KernelManager::new()?;
    let kernel_type = kernel_type.parse::<KernelType>()?;
    let kernel_path = manager.download_kernel(kernel_type)?;
    
    println!("✓ Kernel downloaded: {}", kernel_path.display());
    Ok(())
}

pub fn run_kernel_list() -> Result<()> {
    let manager = KernelManager::new()?;
    let kernels = manager.list_kernels()?;
    
    if kernels.is_empty() {
        println!("No kernels found. Download one with: oci2vm kernel download boot2docker");
        return Ok(());
    }
    
    println!("Available kernels:");
    for (name, path) in kernels {
        let size = if let Ok(metadata) = fs::metadata(&path) {
            format!("{:.1} MB", metadata.len() as f64 / 1024.0 / 1024.0)
        } else {
            "unknown size".to_string()
        };
        println!("  {} ({})", name, size);
    }
    
    Ok(())
}