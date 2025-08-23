use anyhow::Result;
use clap::{ArgAction, Parser, Subcommand};

use crate::convert;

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
    },
}

impl Cli {
    pub fn parse() -> Self {
        <Self as Parser>::parse()
    }

    pub fn run(self) -> Result<()> {
        // Set up logging based on verbosity flags
        let log_level = if self.quiet {
            "warn"
        } else {
            match self.verbose {
                0 => "info",
                1 => "debug",
                _ => "trace",
            }
        };
        crate::util::logging::init_with_level(log_level);

        match self.command {
            Commands::Convert {
                image,
                output,
                size,
            } => convert::run_convert(&image, &output, &size),
        }
    }
}
