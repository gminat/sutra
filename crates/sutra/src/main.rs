use std::{collections::HashMap, path::PathBuf};

use clap::Parser;
use sutra_engine::{Workspace, settings::SutraSettings};

#[derive(Parser)]
pub struct Cli {
    path: PathBuf,
}

pub fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _tokio = zgui::tokio::install()?;

    let cli = Cli::parse();
    let workspace = Workspace::new(cli.path, SutraSettings::default());

    sutra_ui::launch(workspace)?;
    Ok(())
}
