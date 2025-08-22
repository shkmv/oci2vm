use std::process::Command;
use std::path::Path;

use anyhow::{Context, Result};
use log::info;

use crate::kernel::KernelManager;

pub fn run_boot_qemu(
    image_path: &str,
    memory_mb: u32,
    port_forward: Option<String>,
    kernel: Option<String>,
) -> Result<()> {
    let image_path = Path::new(image_path);
    if !image_path.exists() {
        anyhow::bail!("Image file not found: {}", image_path.display());
    }

    // Fix file ownership if needed
    fix_ownership(image_path)?;

    // Get kernel
    let manager = KernelManager::new()?;
    let kernel_path = if let Some(kernel_name) = kernel {
        manager.get_kernel(&kernel_name)
            .ok_or_else(|| anyhow::anyhow!("Kernel not found: {}. Use 'oci2vm kernel list' to see available kernels", kernel_name))?
    } else {
        manager.get_default_kernel()?
    };

    info!("Using kernel: {}", kernel_path.display());

    // Build QEMU command
    let mut cmd = Command::new("qemu-system-x86_64");
    cmd.arg("-kernel").arg(&kernel_path);
    
    // Check if we need initramfs (for system kernels)
    let kernel_name = kernel_path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
        
    if kernel_name == "system-vmlinuz" {
        info!("⚠️  System kernel detected - trying direct boot without initramfs");
        info!("   This may fail if the kernel lacks built-in ext4 support");
        // Skip initramfs to avoid init system conflicts
    }
    
    cmd.arg("-append").arg("root=/dev/vda rw console=ttyS0 init=/sbin/init rootfstype=ext4 fsck.mode=skip quiet loglevel=3");
    cmd.arg("-drive").arg(format!("file={},format=raw,if=virtio", image_path.display()));
    cmd.arg("-m").arg(format!("{}M", memory_mb));
    cmd.arg("-nographic");

    // Add network if port forwarding requested
    if let Some(port_spec) = port_forward {
        let (host_port, guest_port) = parse_port_forward(&port_spec)?;
        cmd.arg("-netdev").arg(format!("user,id=net0,hostfwd=tcp:127.0.0.1:{}-10.0.2.15:{}", host_port, guest_port));
        cmd.arg("-device").arg("e1000,netdev=net0");
        info!("Port forwarding: localhost:{} -> guest:{}", host_port, guest_port);
    }

    info!("Starting QEMU...");
    println!("Press Ctrl+A, X to exit QEMU");
    
    let status = cmd.status().context("Failed to start QEMU. Is qemu-system-x86_64 installed?")?;
    
    if !status.success() {
        anyhow::bail!("QEMU exited with error");
    }

    Ok(())
}

fn fix_ownership(image_path: &Path) -> Result<()> {
    // Check if we can read the file
    if let Err(e) = std::fs::File::open(image_path) {
        info!("Cannot access file: {}", e);
        
        // Get current user info
        let current_user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());
        let uid = unsafe { libc::getuid() };
        let gid = unsafe { libc::getgid() };
        
        info!("Attempting to fix file ownership for: {}", image_path.display());
        
        // Try to fix ownership with sudo
        let status = Command::new("sudo")
            .args(["chown", &format!("{}:{}", uid, gid)])
            .arg(image_path)
            .status();
            
        match status {
            Ok(s) if s.success() => {
                info!("Successfully fixed file ownership");
                // Verify we can now open the file
                if std::fs::File::open(image_path).is_err() {
                    anyhow::bail!("Still cannot access file after ownership fix");
                }
            },
            Ok(_) => anyhow::bail!("Failed to fix file ownership. Please run: sudo chown $USER:$USER {}", image_path.display()),
            Err(e) => anyhow::bail!("Cannot run sudo to fix ownership: {}. Please run: sudo chown $USER:$USER {}", e, image_path.display()),
        }
    }
    Ok(())
}

fn parse_port_forward(spec: &str) -> Result<(u32, u32)> {
    if let Some(colon_pos) = spec.find(':') {
        let host_part = &spec[..colon_pos];
        let guest_part = &spec[colon_pos + 1..];
        
        let host_port: u32 = host_part.parse()
            .with_context(|| format!("Invalid host port: {}", host_part))?;
        let guest_port: u32 = guest_part.parse()
            .with_context(|| format!("Invalid guest port: {}", guest_part))?;
            
        Ok((host_port, guest_port))
    } else {
        // Single port - use same for both
        let port: u32 = spec.parse()
            .with_context(|| format!("Invalid port: {}", spec))?;
        Ok((port, port))
    }
}