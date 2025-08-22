mod cli;
mod convert;
mod validate;
mod util;
mod oci;
mod unpack;
mod fs;
mod init;
mod kernel;
mod boot;
mod microvm;

use anyhow::Result;
use cli::Cli;

fn main() -> Result<()> {
    util::logging::init();
    let cli = Cli::parse();
    cli.run()
}

