use sutra_engine::{Buffer, Transaction, ropey::Rope};
use zgui::prelude::*;

use crate::events::Change;

pub mod deco;
pub mod lexeme;
pub mod ui;

pub extern crate cstree;

pub struct Model {
    pub(crate) buf: StoredValue<Buffer>,
    on_change: Box<dyn Fn(Change) + Send + Sync>,
    text_rev: Trigger,
    sel_rev: Trigger,
}

impl Model {
    pub fn new(buffer: Buffer) -> Self {
        Self {
            buf: StoredValue::new(buffer),
            on_change: Box::new(|_| {}),
            text_rev: Trigger::new(),
            sel_rev: Trigger::new(),
        }
    }

    pub fn on_change(&mut self, f: impl Fn(Change) + Send + Sync + 'static) {
        self.on_change = Box::new(f);
    }

    pub fn rope(&self) -> Rope {
        self.text_rev.track();
        self.buf.with_value(|b| b.text().clone())
    }

    pub fn with<R>(&self, f: impl FnOnce(&Buffer) -> R) -> R {
        self.buf.with_value(f)
    }

    pub fn with_text<R>(&self, f: impl FnOnce(&Buffer) -> R) -> R {
        self.text_rev.track();
        self.buf.with_value(f)
    }

    pub fn apply(&self, tx: &Transaction) {
        self.buf.update_value(|b| b.apply(tx));
        self.text_rev.notify();
        self.sel_rev.notify();
    }

    pub fn set_text(&self, rope: Rope) {
        self.buf.with_value(|buf| {
            self.buf.set_value(Buffer::from_rope(rope, buf.line_type));
        });
    }
}
