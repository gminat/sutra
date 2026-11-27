use jiff::tz::Offset;
use ropey::iter::Lines;
use typst::{
    Library,
    diag::FileResult,
    foundations::{Bytes, Datetime, Duration},
    syntax::{FileId, Source},
    text::{Font, FontBook},
    utils::LazyHash,
};

pub enum Mode {
    Edit,
    Read
}

pub struct SutraWorld {
    mode: Mode,
    offset: Offset,
    library: LazyHash<Library>,
    font_book: LazyHash<FontBook>,
}

impl typst::World for SutraWorld {
    #[doc = " The standard library."]
    #[doc = ""]
    #[doc = " Can be created through `Library::build()`."]
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    #[doc = " Metadata about all known fonts."]
    fn book(&self) -> &LazyHash<FontBook> {
        &self.font_book
    }

    #[doc = " Get the file id of the main source file."]
    fn main(&self) -> FileId {
        todo!()
    }

    #[doc = " Try to access the specified file location as a source file."]
    fn source(&self, id: FileId) -> FileResult<Source> {
        todo!()
    }

    #[doc = " Try to access the specified file."]
    #[doc = ""]
    #[doc = " For file locations for which [`source`](Self::source) succeeds, this"]
    #[doc = " should also succeed. The [`Bytes`] can be cheaply created as a view into"]
    #[doc = " an existing [`Source`] through [`Bytes::from_string`]."]
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        todo!()
    }

    #[doc = " Try to access the font with the given index in the font book."]
    #[doc = ""]
    #[doc = " Note that the index is not guaranteed to be in bounds of the font book"]
    #[doc = " returned by this world\'s `book()` function. This is the case because"]
    #[doc = " this function may be invoked with indices from an outdated or different"]
    #[doc = " font book during incremental compilation validation."]
    fn font(&self, index: usize) -> Option<Font> {
        todo!()
    }

    #[doc = " Get the current date."]
    #[doc = ""]
    #[doc = " If no offset is specified, the local date should be chosen. Otherwise,"]
    #[doc = " the UTC date should be chosen with the corresponding offset."]
    #[doc = ""]
    #[doc = " If this function returns `None`, Typst\'s `datetime` function will"]
    #[doc = " return an error."]
    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        Datetime::today(engine, offset)
    }
}

pub fn render(lines: Lines) {}
