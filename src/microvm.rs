use anyhow::{Context, Result};
use serde_json::json;
use std::fs;
use std::path::Path;
use crate::kernel::{KernelManager, KernelType};

pub fn generate_firecracker_config(
    image_path: &str,
    kernel_path: &str,
    memory_mb: u32,
    vcpu_count: u32,
) -> Result<String> {
    let config = json!({
        "boot-source": {
            "kernel_image_path": kernel_path,
            "boot_args": "console=ttyS0 reboot=k panic=1 pci=off root=/dev/vda rw rootfstype=ext4 init=/sbin/init quiet"
        },
        "drives": [
            {
                "drive_id": "rootfs",
                "path_on_host": image_path,
                "is_root_device": true,
                "is_read_only": false
            }
        ],
        "network-interfaces": [
            {
                "iface_id": "eth0",
                "guest_mac": "AA:FC:00:00:00:01",
                "host_dev_name": "tap0"
            }
        ],
        "machine-config": {
            "vcpu_count": vcpu_count,
            "mem_size_mib": memory_mb
        }
    });

    Ok(serde_json::to_string_pretty(&config)?)
}

pub fn generate_launch_script(
    image_name: &str,
    socket_path: &str,
) -> String {
    format!(r#"#!/bin/bash
set -e

IMAGE_NAME="{}"
SOCKET_PATH="{}"
TAP_DEV="tap0"

# Check if firecracker is installed
if ! command -v firecracker &> /dev/null; then
    echo "Error: firecracker not found. Please install firecracker first."
    echo "  curl -LOJ https://github.com/firecracker-microvm/firecracker/releases/latest/download/firecracker-v1.7.0-x86_64.tgz"
    echo "  tar xzf firecracker-v1.7.0-x86_64.tgz"
    echo "  sudo cp release-v1.7.0-x86_64/firecracker-v1.7.0-x86_64 /usr/local/bin/firecracker"
    exit 1
fi

# Kernel is managed by oci2vm - no download needed

# Setup TAP interface
echo "Setting up TAP interface..."
sudo ip tuntap add $TAP_DEV mode tap || true
sudo ip addr add 172.16.0.1/24 dev $TAP_DEV || true
sudo ip link set $TAP_DEV up || true

echo "Starting Firecracker microVM..."
echo "  Image: $IMAGE_NAME"
echo "  Socket: $SOCKET_PATH"
echo "  Network: 172.16.0.1/24 (host) -> 172.16.0.2 (guest)"
echo ""
echo "To connect to the VM:"
echo "  # SSH (if SSH server is running in container):"
echo "  ssh root@172.16.0.2"
echo ""
echo "To stop the VM:"
echo "  # In another terminal:"
echo "  curl -X PUT 'http+unix://$SOCKET_PATH/actions' -H 'accept: application/json' -H 'Content-Type: application/json' -d '{{\"action_type\": \"SendCtrlAltDel\"}}'"
echo ""

# Clean up socket if it exists
rm -f "$SOCKET_PATH"

# Start Firecracker
exec firecracker --api-sock "$SOCKET_PATH" --config-file ./vm-config.json
"#, image_name, socket_path)
}

pub fn write_microvm_files(
    output_dir: &Path,
    image_path: &str,
    image_name: &str,
) -> Result<()> {
    // Ensure Firecracker kernel is available
    let manager = KernelManager::new()?;
    let kernel_path = manager.download_kernel(KernelType::Firecracker)?;
    
    // Generate config with default settings
    let config = generate_firecracker_config(image_path, kernel_path.to_str().unwrap(), 512, 1)?;
    
    // Write VM config
    let config_path = output_dir.join("vm-config.json");
    fs::write(&config_path, config)
        .with_context(|| format!("Failed to write config to {}", config_path.display()))?;

    // Generate and write launch script
    let socket_path = format!("/tmp/{}.socket", image_name);
    let script = generate_launch_script(image_name, &socket_path);
    let script_path = output_dir.join("launch.sh");
    fs::write(&script_path, script)
        .with_context(|| format!("Failed to write launch script to {}", script_path.display()))?;

    // Make launch script executable
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&script_path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script_path, perms)?;
    }

    println!("Generated microVM files:");
    println!("  Config: {}", config_path.display());
    println!("  Launch script: {}", script_path.display());
    println!();
    println!("To start the microVM:");
    println!("  cd {}", output_dir.display());
    println!("  ./launch.sh");

    Ok(())
}