pub mod settings;

use std::{collections::HashMap, path::PathBuf};

use crate::settings::SutraSettings;
use reactive_stores::Store;
use sutra_files::FileId;
use thiserror::Error;

#[derive(Clone, Debug, Store)]
pub struct Workspace {
    pub root: PathBuf,
    panes: HashMap<PaneId, Pane>,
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

    pub fn get_pane(&self, id: PaneId) -> Option<&Pane> {
        self.panes.get(&id)
    }
}

type PaneId = u32;

#[derive(Clone, Debug, Store)]
pub enum Pane {
    Doc(Document),
}

impl Pane {}

#[derive(Clone, Debug, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    Read,
    Write,
    #[default]
    Preview,
}

#[derive(Clone, Debug, Store)]
pub struct Document {
    pub file_id: FileId,
    pub name: String,
    pub mode: ViewMode,
}

impl Document {
    pub fn new(file_id: FileId, name: String) -> Self {
        Document {
            file_id,
            name,
            mode: ViewMode::default(),
        }
    }
}

pub type Result<T> = std::result::Result<T, SutraError>;

#[derive(Debug, Error)]
pub enum SutraError {
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
}
