use std::fmt::Display;

use ropey::{LineType, Rope, RopeSlice, iter::Lines};

use crate::cursor::{Cursor, Selection};

pub mod cursor;

pub extern crate ropey;

#[derive(Clone, Debug)]
pub struct Buffer {
    text: Rope,
    pub selection: Selection,
    pub mode: EditMode,
    pub line_type: LineType,
}

impl Default for Buffer {
    fn default() -> Self {
        Self {
            text: Default::default(),
            selection: Default::default(),
            mode: Default::default(),
            line_type: LineType::LF_CR,
        }
    }
}

impl Buffer {
    pub fn new(text: &str) -> Self {
        Buffer {
            text: Rope::from_str(text),
            ..Default::default()
        }
    }

    pub fn set_mode(&mut self, mode: EditMode) {
        if self.mode == mode {
            return;
        }
        match &mode {
            EditMode::Insert => {
                self.selection_mut().shrink_heads();
            }
            EditMode::Normal => {
                self.selection_mut().normalize();
            }
            _ => {}
        }
        self.mode = mode;
    }

    pub fn lines(&self) -> Lines<'_> {
        self.text.lines(self.line_type)
    }

    /// Removes the trailing line break of `line`, as `self.line_type` defines it.
    pub fn trim_line<'a>(&self, line: RopeSlice<'a>) -> RopeSlice<'a> {
        match line.trailing_line_break_idx(self.line_type) {
            Some(idx) => line.slice(..idx),
            None => line,
        }
    }

    pub fn num_lines(&self) -> usize {
        self.text.len_lines(self.line_type)
    }

    pub fn num_chars(&self) -> usize {
        self.text.chars().count()
    }

    pub fn content_equals(&self, t: &str) -> bool {
        self.text == t
    }

    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    pub fn selection_mut(&mut self) -> &mut Selection {
        &mut self.selection
    }

    pub fn index_of(&self, line: usize, col: usize) -> usize {
        let offset = self.text.line_to_byte_idx(line, self.line_type);
        offset + col
    }

    pub fn num_words(&self) -> usize {
        let mut count = 0;
        let mut in_word = false;

        for chunk in self.text.chunks() {
            for c in chunk.chars() {
                if c.is_whitespace() {
                    in_word = false;
                } else if !in_word {
                    count += 1;
                    in_word = true;
                }
            }
        }
        count
    }

    pub fn from_rope(text: Rope) -> Self {
        Buffer {
            text,
            ..Default::default()
        }
    }

    pub fn text(&self) -> &Rope {
        &self.text
    }

    pub fn apply(&mut self, tx: &Transaction) {
        tx.changes.apply(&mut self.text);
        if let Some(selection) = &tx.selection {
            self.selection = selection.clone();
        }
    }

    pub fn change(&mut self, map: impl Fn(&Cursor) -> Change) {
        self.apply(&self.mk_change(map));
    }

    pub fn mk_change(&self, map: impl Fn(&Cursor) -> Change) -> Transaction {
        Transaction::change(&self.text, self.selection.cursors().iter().map(map))
    }
}

impl Display for Buffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.text)
    }
}

#[derive(Debug, Clone)]
pub enum Operation {
    Insert(String),
    Keep(usize),
    Delete(usize),
}

pub type Change = (usize, usize, Option<String>);

pub struct Changes {
    ops: Vec<Operation>,
}

impl Changes {
    pub fn apply(&self, content: &mut Rope) {
        let mut pos = 0;
        for operation in &self.ops {
            match operation {
                Operation::Insert(str) => {
                    content.insert(pos, str);
                    pos += str.len();
                }
                Operation::Keep(u) => {
                    pos += u;
                }
                Operation::Delete(num) => {
                    content.remove(pos..pos + num);
                }
            }
        }
    }
}

pub struct Transaction {
    changes: Changes,
    selection: Option<Selection>,
}

impl Transaction {
    pub fn change(doc: &Rope, changes: impl Iterator<Item = Change>) -> Self {
        let len = doc.len();
        let mut ops = Vec::new();
        let mut pos = 0;

        for (from, to, replacement) in changes {
            if from > pos {
                ops.push(Operation::Keep(from - pos));
            }
            if to > from {
                ops.push(Operation::Delete(to - from));
            }
            if let Some(s) = replacement {
                ops.push(Operation::Insert(s));
            }
            pos = to;
        }
        if pos < len {
            ops.push(Operation::Keep(len - pos));
        }

        Transaction {
            changes: Changes { ops },
            selection: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, strum::Display)]
pub enum EditMode {
    #[default]
    Normal,
    Insert,
    Select,
}
