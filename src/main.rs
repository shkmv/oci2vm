mod cli;
mod convert;
mod fs;
mod init;
mod oci;
mod unpack;
mod util;

use anyhow::Result;
use cli::Cli;

fn main() -> Result<()> {
    let cli = Cli::parse();
    cli.run()
}
