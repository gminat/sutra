use std::fmt::Debug;

use cstree::{Syntax, syntax::ResolvedNode};
use sutra_engine::ropey::Rope;

pub trait Style: Debug + Copy + Clone + PartialEq {
    fn class(&self) -> &str;
}

pub trait Grammar {
    type Style: Style;
    type Syntax: Syntax;

    fn parse(&mut self, src: &Rope) -> ResolvedNode<Self::Syntax>;

    fn newline() -> Self::Syntax;
}

#[derive(Clone, PartialEq)]
pub struct Lexeme<T: Grammar> {
    pub kind: T::Syntax,
    pub text: String,
    pub start: u32,
    pub decos: Vec<T::Style>,
}

#[derive(Clone, PartialEq)]
pub struct Line<T: Grammar> {
    pub start: u32,
    pub end: u32,
    pub pieces: Vec<Lexeme<T>>,
}

pub fn to_lines<T: Grammar>(root: &ResolvedNode<T::Syntax>) -> Vec<Line<T>> {
    let mut lines = vec![Line {
        start: 0,
        end: 0,
        pieces: Vec::new(),
    }];
    for el in root.descendants_with_tokens() {
        let Some(tok) = el.as_token() else { continue };
        let start: u32 = tok.text_range().start().into();
        let end = start + tok.text().len() as u32;
        if tok.kind() == T::newline() {
            lines.last_mut().unwrap().end = start;
            lines.push(Line {
                start: end,
                end,
                pieces: Vec::new(),
            });
            continue;
        }
        let line = lines.last_mut().unwrap();
        line.end = end;
        line.pieces.push(Lexeme {
            kind: tok.kind(),
            text: tok.text().to_string(),
            start,
            decos: Vec::new(),
        });
    }
    lines
}
