//! Portable mod checker sharing the developer CLI validation code.
use clap::Parser;
use poz2_vfs::{Vfs, discover_coh2_install};
use std::path::PathBuf;

#[path = "../src/mod_check.rs"]
mod mod_check;

#[derive(Parser)]
struct Args {
    #[arg(long)]
    coh2_dir: Option<PathBuf>,
    #[arg(long, default_value = "english")]
    locale: String,
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Subcommand)]
enum Command {
    /// Validate one native pack or a directory of packs.
    ModCheck { path: PathBuf },
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let Command::ModCheck { path } = args.command;
    let game = discover_coh2_install(args.coh2_dir.as_deref())
        .ok()
        .and_then(|dir| Vfs::mount(&dir, &args.locale).ok());
    mod_check::run(&path, game.as_ref())
}
