# oci2vm

Convert OCI/Docker container images into bootable VM disk images. This tool safely extracts container layers into a filesystem, injects a minimal init system, and packages everything into an ext4 disk image that can be booted as a virtual machine.

## Features

- Security-first design with path traversal protection and size limits
- Minimal init system with networking setup and container compatibility  
- Uses Docker CLI for image fetching with platform support
- Native ext4 tools or containerized fallback
- Built-in image validation and health checks
- Compatible with QEMU, Firecracker, and other hypervisors

## Installation

### From Source
```bash
git clone https://github.com/shkmv/oci2vm
cd oci2vm
cargo build --release
sudo cp target/release/oci2vm /usr/local/bin/
```

### Prerequisites
- **Docker**: Required for fetching container images
- **Native mode** (recommended): `mkfs.ext4`, `rsync`, `e2fsprogs`
- **Container mode** (fallback): Docker with privileged container support

## Quick Start

```bash
# Convert Alpine Linux to bootable VM image
oci2vm convert alpine:3.19 -o alpine.ext4 --docker

# Validate the created image
oci2vm validate alpine.ext4

# Set up kernel for QEMU (recommended)
oci2vm kernel download boot2docker

# Boot with QEMU (simplified!)
oci2vm boot alpine.ext4 --memory 512
```

## Usage

### Convert Command

```bash
oci2vm convert [OPTIONS] <IMAGE> --output <FILE>
```

**Arguments:**
- `<IMAGE>` - Container image reference (e.g., `nginx:alpine`, `ghcr.io/user/app:v1.0`)

**Options:**
- `-o, --output <FILE>` - Output ext4 file path (required)
- `--size <SIZE>` - Disk image size: `auto` (default), `1G`, `500M`, or plain MB
- `--platform <PLATFORM>` - Target platform: `linux/amd64` (default) or `linux/arm64`
- `--init <INIT>` - Init system: `minimal` (default) or `none`
- `--docker` - Force Docker-based ext4 builder instead of native tools
- `--preserve-suid` - Keep suid/sgid bits (removed by default for security)
- `--microvm` - Generate Firecracker microVM config and launch script
- `-v, --verbose` - Increase verbosity (-v, -vv for more detail)
- `-q, --quiet` - Reduce output

### Validate Command

```bash
oci2vm validate <FILE>
```

Checks ext4 filesystem integrity and reports status.

### Kernel Management

```bash
# Download/setup kernel for virtualization
oci2vm kernel download boot2docker    # QEMU-compatible kernel (recommended for QEMU)
oci2vm kernel download firecracker    # Firecracker-specific kernel (for Firecracker VMs only)

# List available kernels
oci2vm kernel list
```

**Kernel Compatibility:**
- **boot2docker kernel**: QEMU-compatible, self-contained, works with `oci2vm boot` command
- **firecracker kernel**: Only for Firecracker VMs, incompatible with QEMU
- **system kernel**: May require initramfs, automatically detected and used if available

### Boot Command (QEMU)

```bash
oci2vm boot <IMAGE> [OPTIONS]
```

**Options:**
- `-m, --memory <MB>` - Memory size in MB (default: 512)
- `-p, --port <PORT>` - Port forwarding: `host:guest` or single port
- `-k, --kernel <NAME>` - Specific kernel to use

**Examples:**
```bash
# Basic boot
oci2vm boot alpine.ext4

# With custom memory and port forwarding
oci2vm boot postgres-vm.ext4 -m 1024 -p 15432:5432

# Access via: psql -h localhost -p 15432 -U postgres
```

## Examples

### Basic Conversion

```bash
# Convert Alpine Linux (minimal base)
oci2vm convert alpine:3.19 -o alpine-vm.ext4 --docker

# Convert Ubuntu with specific size
oci2vm convert ubuntu:22.04 -o ubuntu-vm.ext4 --docker --size 2G

# Convert for ARM64 architecture
oci2vm convert alpine:3.19 -o alpine-arm64.ext4 --docker --platform linux/arm64
```

### Web Applications

```bash
# Convert and boot Nginx web server
oci2vm convert nginx:alpine -o nginx-vm.ext4 --docker
oci2vm boot nginx-vm.ext4 -p 8080:80

# Convert and boot PostgreSQL with port forwarding
oci2vm convert postgres:15-alpine -o postgres-vm.ext4 --docker --size 1G
oci2vm boot postgres-vm.ext4 -m 1024 -p 15432:5432
```

### Advanced Options

```bash
# Skip init injection (for images with existing init)
oci2vm convert myimage:latest -o myimage.ext4 --docker --init none

# Preserve special permissions (use with caution)
oci2vm convert myimage:latest -o myimage.ext4 --docker --preserve-suid

# Use specific kernel for boot
oci2vm kernel download firecracker
oci2vm boot myimage.ext4 -k firecracker-vmlinux.bin
```

### Complete Workflow

```bash
# 1. Convert PostgreSQL image
oci2vm convert postgres:15-alpine -o postgres-vm.ext4 --docker --size 1G

# 2. Validate the image
oci2vm validate postgres-vm.ext4

# 3. Set up kernel (one-time setup)
oci2vm kernel download boot2docker

# 4. Boot with port forwarding
oci2vm boot postgres-vm.ext4 -m 1024 -p 15432:5432

# 5. Connect from host (in another terminal)
# psql -h localhost -p 15432 -U postgres
```

### MicroVM Workflow

```bash
# 1. Convert with microVM option
oci2vm convert alpine:3.19 -o alpine-vm.ext4 --docker --microvm

# 2. Generated files: alpine-vm.ext4, vm-config.json, launch.sh
# 3. Start the microVM
./launch.sh

# The script automatically:
#   - Downloads Firecracker kernel if needed
#   - Sets up TAP networking
#   - Starts Firecracker with proper config
```

### Firecracker MicroVMs

```bash
# Method 1: Automatic (recommended)
oci2vm convert alpine:3.19 -o alpine-fc.ext4 --docker --microvm
./launch.sh

# Method 2: Manual configuration
oci2vm convert alpine:3.19 -o alpine-fc.ext4 --docker

# Create Firecracker configuration manually
cat > vm-config.json << EOF
{
  "boot-source": {
    "kernel_image_path": "./vmlinux.bin",
    "boot_args": "console=ttyS0 reboot=k panic=1 pci=off root=/dev/vda rw rootfstype=ext4 init=/sbin/init"
  },
  "drives": [
    {
      "drive_id": "rootfs",
      "path_on_host": "alpine-fc.ext4",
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
    "vcpu_count": 1,
    "mem_size_mib": 512
  }
}
EOF

# Download kernel and setup networking
curl -Lo vmlinux.bin https://s3.amazonaws.com/spec.ccfc.min/img/quickstart_guide/x86_64/kernels/vmlinux.bin
sudo ip tuntap add tap0 mode tap
sudo ip addr add 172.16.0.1/24 dev tap0
sudo ip link set tap0 up

# Start Firecracker VM
sudo firecracker --api-sock /tmp/firecracker.socket --config-file vm-config.json
```

### Docker-style Applications

```bash
# Convert Redis
oci2vm convert redis:alpine -o redis-vm.ext4 --docker --size 512M

# Convert Node.js application  
oci2vm convert node:18-alpine -o node-app.ext4 --docker --size 1G

# Convert Python web server
oci2vm convert python:3.11-slim -o python-web.ext4 --docker --size 800M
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
4. **Package**: Creates ext4 filesystem using native tools or Docker container
5. **Optimize**: Runs e2fsck and resize2fs for minimal size

## Configuration

The created VM images include:
- **`/.container.json`** - Container configuration (entrypoint, cmd, env, workdir)
- **`/sbin/init`** - Minimal init script with PID 1 semantics
- **Standard directories** - `/proc`, `/sys`, `/dev`, `/run`, `/tmp` created as needed

## Troubleshooting

### Permission Denied on Mount
```bash
# Use Docker builder instead of native tools
oci2vm convert myimage -o myimage.ext4 --docker
```

### No Shell in Image
Some minimal images lack `/bin/sh`. The init system will report this and suggest alternatives.

### Network Inside VM
The minimal init automatically:
- Brings up loopback interface
- Attempts DHCP on eth0 using udhcpc, dhclient, or dhcpcd
- Network configuration depends on your VM host setup

### Boot Messages and Init System
When booting with system kernels, you may see messages like:
```
can't run '/sbin/openrc': No such file or directory
```
This is normal - the Arch initramfs is trying to find the system init. The container's minimal init (`/sbin/init`) will take over and start your containerized application. Look for messages like:
```
[init] starting minimal init
[init] exec: /usr/local/bin/docker-entrypoint.sh postgres
```

### Docker Builder Setup
If you see "builder image not found":
```bash
# Build the helper container
docker build -t capsulevm/oci2vm-builder:latest docker/oci2vm-builder

# Then retry with --docker flag
oci2vm convert alpine:3.19 -o alpine.ext4 --docker
```

### QEMU Setup
For QEMU virtualization, you need a compatible kernel with required drivers:

```bash
# Fix file ownership (Docker creates files as root)
sudo chown $USER:$USER *.ext4

# Option 1: Download a compatible kernel
wget https://github.com/boot2docker/boot2docker/releases/download/v19.03.12/vmlinuz64 -O vmlinuz

# Option 2: Use system kernel (may need initrd for modern systems)
# sudo cp /boot/vmlinuz-linux vmlinuz

# Basic boot examples
# Alpine (minimal)
qemu-system-x86_64 \
  -kernel vmlinuz \
  -append "root=/dev/sda rw console=ttyS0 init=/sbin/init" \
  -drive file=alpine.ext4,format=raw \
  -m 512M -nographic

# PostgreSQL with networking (use different host port if 5432 busy)
qemu-system-x86_64 \
  -kernel vmlinuz \
  -append "root=/dev/sda rw console=ttyS0 init=/sbin/init" \
  -drive file=postgres-vm.ext4,format=raw \
  -m 1G \
  -netdev user,id=net0,hostfwd=tcp::15432-:5432 \
  -device e1000,netdev=net0 \
  -nographic

# Note: Modern system kernels may need initrd and specific drivers
# For production use, prefer Firecracker or container runtimes
```

### Firecracker Setup
For Firecracker microVMs, you'll need:
```bash
# Download Firecracker binary
curl -LOJ https://github.com/firecracker-microvm/firecracker/releases/latest/download/firecracker-v1.7.0-x86_64.tgz
tar xzf firecracker-v1.7.0-x86_64.tgz
sudo cp release-v1.7.0-x86_64/firecracker-v1.7.0-x86_64 /usr/local/bin/firecracker

# Download kernel (use Firecracker's recommended kernel)
wget https://s3.amazonaws.com/spec.ccfc.min/img/quickstart_guide/x86_64/kernels/vmlinux.bin

# Set up TAP interface for networking
sudo ip tuntap add tap0 mode tap
sudo ip addr add 172.16.0.1/24 dev tap0
sudo ip link set tap0 up
```

## Security

oci2vm implements multiple security measures:
- **Path validation**: Rejects `..` and absolute paths to prevent traversal attacks
- **Link validation**: Validates symlink and hardlink targets stay within rootfs
- **Device filtering**: Skips block devices, character devices, and FIFOs
- **Permission stripping**: Removes suid/sgid bits by default
- **Size limits**: Default 2GB extraction limit and 200k file limit
- **Whiteout handling**: Properly processes Docker layer deletion markers

## Limitations (v0.1)

- Linux x86_64/ARM64 only
- ext4 filesystem only  
- Requires Docker for image fetching
- No private registry authentication
- No systemd support
- Basic init system (sufficient for most containers)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup and contribution guidelines.

## License

Licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE) for details.
