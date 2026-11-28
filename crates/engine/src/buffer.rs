use ropey::{Rope, iter::Lines};
use zgui::{prelude::Track, reactive::ArcTrigger};

pub enum Mode {
    Read,
    Write,
    Preview
}

#[derive(Clone, Debug, Default)]
pub struct Buffer {
    text: Rope,
    trigger: ArcTrigger,
}

impl Buffer {
    pub fn new(content: &str) -> Buffer {
        Buffer {
            text: Rope::from_str(content),
            ..Buffer::default()
        }
    }

    pub fn lines(&self) -> Lines<'_> {
        self.trigger.track();
        self.text.lines()
    }
}
