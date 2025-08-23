mod cli;
mod convert;
mod util;
mod oci;
mod unpack;
mod fs;
mod init;

use anyhow::Result;
use cli::Cli;

fn main() -> Result<()> {
    let cli = Cli::parse();
    cli.run()
}

