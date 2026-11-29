pub mod buffer;
pub mod settings;

use std::{collections::HashMap, path::PathBuf};

use crate::{buffer::Mode, settings::SutraSettings};
use reactive_stores::Store;
use sutra_files::FileId;
use thiserror::Error;

#[derive(Clone, Debug, Store)]
pub struct Workspace {
    pub root: PathBuf,
    pub panes: HashMap<PaneId, Pane>,
    active_pane: Option<PaneId>,
    pub settings: SutraSettings,
}

impl Workspace {
    pub fn new(root: PathBuf, settings: SutraSettings) -> Self {
        Workspace {
            root,
            settings,
            active_pane: None,
            panes: HashMap::new(),
        }
    }

    pub fn add_pane(&mut self, pane: Pane) -> PaneId {
        let id = self.panes.len() as PaneId;
        self.panes.insert(id, pane);
        id
    }
}

type PaneId = u32;

#[derive(Clone, Debug, Store)]
pub struct Pane {
    doc: Doc,
}

impl Pane {}

#[derive(Clone, Debug, Store)]
pub struct Doc {
    pub file_id: FileId,
    pub name: String,
    pub mode: Mode,
}

pub type Result<T> = std::result::Result<T, SutraError>;

#[derive(Debug, Error)]
pub enum SutraError {
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
}
