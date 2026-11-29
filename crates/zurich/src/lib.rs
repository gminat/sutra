use ropey::Rope;
use sutra_engine::{Buffer, Transaction};
use zgui::prelude::*;

pub mod deco;
pub mod lexeme;
pub mod ui;

pub extern crate cstree;
pub extern crate ropey;

#[derive(Clone, Copy)]
pub struct Model {
    buf: StoredValue<Buffer>,
    text_rev: Trigger,
    sel_rev: Trigger,
}

impl Model {
    pub fn new(rope: Rope) -> Self {
        Self {
            buf: StoredValue::new(Buffer::from_rope(rope)),
            text_rev: Trigger::new(),
            sel_rev: Trigger::new(),
        }
    }

    pub fn rope(&self) -> Rope {
        self.text_rev.track();
        self.buf.with_value(|b| b.text().clone())
    }

    pub fn with<R>(&self, f: impl FnOnce(&Buffer) -> R) -> R {
        self.buf.with_value(f)
    }

    pub fn apply(&self, tx: &Transaction) {
        self.buf.update_value(|b| b.apply(tx));
        self.text_rev.notify();
        self.sel_rev.notify();
    }

    pub fn set_text(&self, rope: Rope) {
        self.buf.set_value(Buffer::from_rope(rope));
    }
}
