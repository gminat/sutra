pub mod buffer;

use std::{collections::HashMap, path::Path};

use crate::buffer::Buffer;
use reactive_stores::Store;

#[derive(Clone, Debug, Default, Store)]
pub struct Workspace {
    panes: HashMap<PaneId, Pane>,
    active_pane: Option<PaneId>,
}

impl Workspace {
    pub fn of(path: &Path) -> Workspace {
        let mut workspace = Workspace::default();
        if !path.is_dir() {
            workspace.add_pane(Pane::open(path));
        }
        workspace
    }

    pub fn add_pane(&mut self, pane: Pane) -> PaneId {
        let id = self.panes.len() as PaneId;
        self.panes.insert(id, pane);
        id
    }
}

type PaneId = u32;

#[derive(Clone, Debug, Default, Store)]
pub struct Pane {
    buffer: Buffer,
}

impl Pane {
    pub fn open(path: &Path) -> Pane {
        let text = std::fs::read_to_string(path).unwrap();
        let buffer = Buffer::new(&text);
        Pane { buffer }
    }
}
