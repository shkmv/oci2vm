use anyhow::Result;
use clap::{ArgAction, Parser, Subcommand, ValueEnum};

use crate::{convert, validate, kernel, boot};

#[derive(Parser, Debug)]
#[command(name = "oci2vm", version, about = "Convert OCI images to VM disks")] 
pub struct Cli {
    /// Increase verbosity (-v, -vv)
    #[arg(short, long, action = ArgAction::Count)]
    verbose: u8,

    /// Reduce output noise
    #[arg(short, long, action = ArgAction::SetTrue)]
    quiet: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Convert an OCI image to an ext4 disk image
    Convert {
        /// Image reference (e.g. alpine:3.19)
        image: String,
        /// Output file path (.ext4)
        #[arg(short, long)]
        output: String,
        /// Size of the disk image (e.g. 1G, 500M, or 'auto')
        #[arg(long, default_value = "auto")]
        size: String,
        /// Target platform (linux/amd64 or linux/arm64)
        #[arg(long, default_value = "linux/amd64")]
        platform: String,
        /// Init strategy
        #[arg(long, value_enum, default_value_t = InitKind::Minimal)]
        init: InitKind,
        /// Force docker-based builder for ext4
        #[arg(long, action = ArgAction::SetTrue)]
        docker: bool,
        /// Preserve suid/sgid bits when unpacking
        #[arg(long, action = ArgAction::SetTrue)]
        preserve_suid: bool,
        /// Generate microVM config and launch script for Firecracker
        #[arg(long, action = ArgAction::SetTrue)]
        microvm: bool,
    },

    /// Validate an ext4 image
    Validate {
        /// Path to ext4 image
        file: String,
    },

    /// Manage kernels for virtualization
    Kernel {
        #[command(subcommand)]
        action: KernelAction,
    },

    /// Boot VM image with QEMU
    Boot {
        /// Path to ext4 image
        image: String,
        /// Memory size in MB
        #[arg(short, long, default_value = "512")]
        memory: u32,
        /// Port forwarding (host:guest or single port)
        #[arg(short, long)]
        port: Option<String>,
        /// Specific kernel to use
        #[arg(short, long)]
        kernel: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
enum KernelAction {
    /// Download a kernel
    Download {
        /// Kernel type (boot2docker, firecracker)
        #[arg(value_enum, default_value_t = KernelTypeArg::Boot2Docker)]
        kernel_type: KernelTypeArg,
    },
    /// List available kernels
    List,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
enum KernelTypeArg {
    #[value(name = "boot2docker")]
    Boot2Docker,
    #[value(name = "firecracker")]
    Firecracker,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
pub enum InitKind {
    Minimal,
    None,
}

impl Cli {
    pub fn parse() -> Self { <Self as Parser>::parse() }

    pub fn run(self) -> Result<()> {
        match self.command {
            Commands::Convert { image, output, size, platform, init, docker, preserve_suid, microvm } => {
                convert::run_convert(&image, &output, &size, &platform, init, docker, preserve_suid, microvm)
            }
            Commands::Validate { file } => validate::run_validate(&file),
            Commands::Kernel { action } => {
                match action {
                    KernelAction::Download { kernel_type } => {
                        let kernel_str = match kernel_type {
                            KernelTypeArg::Boot2Docker => "boot2docker",
                            KernelTypeArg::Firecracker => "firecracker",
                        };
                        kernel::run_kernel_download(kernel_str)
                    }
                    KernelAction::List => kernel::run_kernel_list(),
                }
            }
            Commands::Boot { image, memory, port, kernel } => {
                boot::run_boot_qemu(&image, memory, port, kernel)
            }
        }
    }
}

