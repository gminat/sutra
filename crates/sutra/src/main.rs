use std::path::PathBuf;

use clap::Parser;
use sutra_engine::Workspace;
use sutra_ui::UiResult;
use zgui::prelude::*;

#[derive(Parser)]
pub struct Cli {
    path: Option<PathBuf>,
}

pub fn main() -> UiResult<()> {
    let cli = Cli::parse();
    let workspace = if let Some(path) = cli.path {
        Workspace::of(&path)
    } else {
        Workspace::default()
    };
    sutra_ui::launch(workspace)
}
