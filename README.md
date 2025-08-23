# oci2vm

Convert OCI/Docker container images into bootable VM disk images. This tool safely extracts container layers into a filesystem, injects a minimal init system, and packages everything into an ext4 disk image that can be booted as a virtual machine.

## Features

- **Security-first design** with path traversal protection and size limits
- **Minimal init system** with networking setup and container compatibility  
- **Docker CLI integration** for reliable image fetching
- **Container-based ext4 builder** for consistent results across environments
- **Focused functionality** - does one thing well: OCI → VM conversion

## Installation

### From Source
```bash
git clone https://github.com/shkmv/oci2vm
cd oci2vm
cargo build --release
sudo cp target/release/oci2vm /usr/local/bin/
```

### Prerequisites
- **Docker**: Required for fetching container images and ext4 creation

## Quick Start

```bash
# Convert Alpine Linux to bootable VM image
oci2vm convert alpine:3.19 -o alpine.ext4

# That's it! Use the resulting alpine.ext4 with any virtualization platform:
# - QEMU: qemu-system-x86_64 -drive file=alpine.ext4,format=raw -m 512M
# - VMware: Import as raw disk
# - Firecracker: Use in drive configuration
```

## Usage

```bash
oci2vm convert <IMAGE> -o <OUTPUT.ext4> [--size SIZE]
```

**Arguments:**
- `<IMAGE>` - Container image reference (e.g., `alpine:3.19`, `nginx:alpine`, `ghcr.io/user/app:v1.0`)
- `-o, --output <FILE>` - Output ext4 file path (required)

**Options:**
- `--size <SIZE>` - Disk image size: `auto` (default), `1G`, `500M`, or plain MB
- `-v, --verbose` - Show detailed conversion progress (-v for debug, -vv for trace)
- `-q, --quiet` - Suppress conversion progress (Docker/container output still shown)

## Examples

### Basic Conversion

```bash
# Convert Alpine Linux (minimal base)
oci2vm convert alpine:3.19 -o alpine-vm.ext4

# Convert Ubuntu with specific size  
oci2vm convert ubuntu:22.04 -o ubuntu-vm.ext4 --size 2G

# Convert web applications
oci2vm convert nginx:alpine -o nginx-vm.ext4
oci2vm convert postgres:15-alpine -o postgres-vm.ext4 --size 1G
oci2vm convert redis:alpine -o redis-vm.ext4 --size 512M
```

### Using the VM Images

Once converted, use the ext4 images with any virtualization platform:

```bash
# QEMU (basic boot)
qemu-system-x86_64 \
  -drive file=alpine-vm.ext4,format=raw \
  -m 512M -nographic \
  -kernel vmlinuz \
  -append "root=/dev/vda rw console=ttyS0 init=/sbin/init"

# QEMU (with networking for web apps)  
qemu-system-x86_64 \
  -drive file=nginx-vm.ext4,format=raw \
  -m 512M -nographic \
  -kernel vmlinuz \
  -append "root=/dev/vda rw console=ttyS0 init=/sbin/init" \
  -netdev user,id=net0,hostfwd=tcp::8080-:80 \
  -device e1000,netdev=net0

# Firecracker (create config and launch)
cat > vm-config.json << EOF
{
  "boot-source": {
    "kernel_image_path": "./vmlinux.bin",
    "boot_args": "console=ttyS0 root=/dev/vda rw rootfstype=ext4 init=/sbin/init"
  },
  "drives": [
    {"drive_id": "rootfs", "path_on_host": "alpine-vm.ext4", "is_root_device": true}
  ],
  "machine-config": {"vcpu_count": 1, "mem_size_mib": 512}
}
EOF

firecracker --api-sock /tmp/firecracker.socket --config-file vm-config.json
```

## How It Works

1. **Fetch**: Uses `docker pull` and `docker save` to obtain image layers
2. **Extract**: Safely unpacks layers with security validation:
   - Path traversal protection
   - Device file filtering  
   - Size and file count limits
   - Docker whiteout handling
3. **Init**: Injects minimal PID 1 init system that:
   - Mounts essential filesystems (`/proc`, `/sys`, `/dev`)
   - Configures networking with DHCP
   - Executes container's ENTRYPOINT/CMD
   - Handles signals and zombie processes
4. **Package**: Creates ext4 filesystem using containerized builder
5. **Optimize**: Runs e2fsck and resize2fs for minimal size

## VM Image Structure

The created VM images include:
- **`/.container.json`** - Container configuration (entrypoint, cmd, env, workdir)
- **`/sbin/init`** - Minimal init script with PID 1 semantics
- **Standard directories** - `/proc`, `/sys`, `/dev`, `/run`, `/tmp` created as needed

## Troubleshooting

### Docker Builder Setup
If you see "builder image not found":
```bash
# Build the helper container
docker build -t capsulevm/oci2vm-builder:latest docker/oci2vm-builder
```

### No Shell in Image
Some minimal images lack `/bin/sh`. The init system will report this and suggest alternatives.

### Network Inside VM
The minimal init automatically:
- Brings up loopback interface  
- Attempts DHCP on eth0 using udhcpc, dhclient, or dhcpcd
- Network configuration depends on your VM host setup

### File Ownership
Docker creates files as root. Fix with:
```bash
sudo chown $USER:$USER *.ext4
```

### Getting Kernels
For QEMU, you need a compatible kernel:
```bash
# Download boot2docker kernel (recommended)
wget https://github.com/boot2docker/boot2docker/releases/download/v19.03.12/vmlinuz64 -O vmlinuz

# Or use system kernel (may need initrd)
sudo cp /boot/vmlinuz-linux vmlinuz
```

For Firecracker:
```bash  
# Download Firecracker kernel
wget https://s3.amazonaws.com/spec.ccfc.min/img/quickstart_guide/x86_64/kernels/vmlinux.bin
```

## Security

oci2vm implements multiple security measures:
- **Path validation**: Rejects `..` and absolute paths to prevent traversal attacks
- **Link validation**: Validates symlink and hardlink targets stay within rootfs
- **Device filtering**: Skips block devices, character devices, and FIFOs
- **Permission stripping**: Removes suid/sgid bits by default
- **Size limits**: Default 2GB extraction limit and 200k file limit
- **Whiteout handling**: Properly processes Docker layer deletion markers

## Limitations

- Linux x86_64 only (ARM64 support planned)
- ext4 filesystem only  
- Requires Docker for image fetching and building
- No private registry authentication (use `docker login` first)
- No systemd support (minimal init only)
- Single command focus (no built-in virtualization)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup and contribution guidelines.

## License

Licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE) for details.
