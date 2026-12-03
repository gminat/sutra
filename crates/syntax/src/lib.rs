use std::sync::Arc;

use cstree::{
    Syntax,
    build::{GreenNodeBuilder, NodeCache},
    interning::MultiThreadedTokenInterner,
    syntax::{ResolvedNode, SyntaxNode},
};

use sutra_engine::{Buffer, EditMode};
use sutra_zurich::{
    deco::Decorations, lexeme::Grammar, ropey::{Rope, RopeSlice},
};
use text_size::TextRange;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Selection,
    Cursor,
}

impl sutra_zurich::lexeme::Style for Style {
    fn class(&self) -> &str {
        match self {
            Style::Selection => "selection",
            Style::Cursor => "cursor",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Syntax)]
#[repr(u32)]
pub enum SyntaxKind {
    Root,
    Newline,
    Text,
    Whitespace,
}

pub struct BufferGrammar {
    cache: NodeCache<'static, Interner>,
}

impl Grammar for BufferGrammar {
    type Style = Style;
    type Syntax = SyntaxKind;

    fn parse(&mut self, src: &Rope) -> ResolvedNode<Self::Syntax> {
        let mut p = Parser {
            tokens: lex(src),
            pos: 0,
            builder: GreenNodeBuilder::with_cache(&mut self.cache),
        };
        p.parse_root();
        let (green, _) = p.builder.finish();
        SyntaxNode::new_root_with_resolver(green, self.cache.interner().clone())
    }

    fn newline() -> Self::Syntax {
        SyntaxKind::Newline
    }
}

type Interner = Arc<MultiThreadedTokenInterner>;

struct Parser<'s, 'c> {
    tokens: Vec<(SyntaxKind, RopeSlice<'s>)>,
    pos: usize,
    builder: GreenNodeBuilder<'c, 'static, SyntaxKind, Interner>,
}

impl Parser<'_, '_> {
    fn peek(&self) -> Option<SyntaxKind> {
        self.tokens.get(self.pos).map(|t| t.0)
    }

    fn bump(&mut self) {
        let (kind, text) = self.tokens[self.pos];
        self.builder.token(kind, text.as_str().unwrap());
        self.pos += 1;
    }

    fn parse_root(&mut self) {
        self.builder.start_node(SyntaxKind::Root);
        while let Some(_kind) = self.peek() {
            self.bump();
        }
        self.builder.finish_node();
    }
}

pub fn lex(src: &Rope) -> Vec<(SyntaxKind, RopeSlice<'_>)> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut pos = 0;
    let mut cur: Option<SyntaxKind> = None;

    for c in src.chars() {
        let kind = classify(c);
        if let Some(prev) = cur
            && (prev == SyntaxKind::Newline || prev != kind)
        {
            out.push((prev, src.byte_slice(start..pos)));
            start = pos;
        }
        cur = Some(kind);
        pos += c.len_utf8();
    }
    if let Some(prev) = cur {
        out.push((prev, src.byte_slice(start..pos)));
    }
    out
}

fn classify(c: char) -> SyntaxKind {
    match c {
        '\n' => SyntaxKind::Newline,
        c if c.is_whitespace() => SyntaxKind::Whitespace,
        _ => SyntaxKind::Text,
    }
}

pub fn visible_decorations(buffer: &Buffer) -> Decorations<BufferGrammar> {
    let sel = buffer.selection();
    let mode = buffer.mode;
    let mut all = Decorations::default();
    for cursor in sel.cursors() {
        let start = (cursor.head.min(cursor.anchor) as u32).into();
        let end = (cursor.head.max(cursor.anchor) as u32).into();
        if matches!(mode, EditMode::Insert) {
            all.add(TextRange::new(start, end), Style::Cursor);
            continue;
        }
        all.add(TextRange::new(start, end), Style::Selection);
    }
    all
}
