use std::collections::HashMap;

use jiff::{Timestamp, tz::Offset};
use ropey::iter::Lines;
use sutra_engine::buffer::Mode;
use thiserror::Error;
use typst::{
    Library, LibraryExt,
    diag::{FileError, FileResult},
    foundations::{Bytes, Datetime, Duration},
    syntax::{FileId, PathError, RootedPath, Source, VirtualPath, VirtualRoot},
    text::{Font, FontBook},
    utils::LazyHash,
};

#[derive(Debug, Error)]
pub enum TypstError {
    #[error("invalid file name: '{0}'")]
    InvalidFileName(String),
    #[error("invalid path: '{0}'")]
    InvalidPath(#[from] PathError),
}

pub type Result<T> = std::result::Result<T, TypstError>;

pub struct SutraWorld {
    mode: Mode,
    user_id: FileId,
    wrapper_id: FileId,
    offset: Offset,
    sources: HashMap<FileId, Source>,
    library: LazyHash<Library>,
    font_book: LazyHash<FontBook>,
}

impl SutraWorld {
    pub fn new(name: String, text: String, offset: Offset, mode: Mode) -> Result<SutraWorld> {
        let user = virtual_source(name.clone(), text)?;
        let wrapper = virtual_source("__wrapper.typ".into(), wrapper_text(name, 600))?;

        let user_id = user.id();
        let wrapper_id = wrapper.id();

        let mut sources = HashMap::new();
        sources.insert(user_id, user);
        sources.insert(wrapper_id, wrapper);

        let lib = Library::builder().build();
        let fonts = FontBook::new();

        Ok(Self {
            mode,
            user_id,
            wrapper_id,
            sources,
            offset,
            library: LazyHash::new(lib),
            font_book: LazyHash::new(fonts),
        })
    }
}

fn wrapper_text(main: String, w: u32) -> String {
    format!("#set page(width: {w}pt, height: auto, margin: 0pt)\n#include \"{main}\"\n")
}

fn virtual_source(name: String, text: String) -> Result<Source> {
    let id = FileId::new(RootedPath::new(
        VirtualRoot::Project,
        VirtualPath::new(name)?,
    ));
    Ok(Source::new(id, text))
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
        if matches!(self.mode, Mode::Preview) {
            self.wrapper_id
        } else {
            self.user_id
        }
    }

    #[doc = " Try to access the specified file location as a source file."]
    fn source(&self, id: FileId) -> FileResult<Source> {
        self.sources
            .get(&id)
            .cloned()
            .ok_or_else(|| FileError::NotFound(id.vpath().get_without_slash().into()))
    }

    #[doc = " Try to access the specified file."]
    #[doc = ""]
    #[doc = " For file locations for which [`source`](Self::source) succeeds, this"]
    #[doc = " should also succeed. The [`Bytes`] can be cheaply created as a view into"]
    #[doc = " an existing [`Source`] through [`Bytes::from_string`]."]
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        let source = self.source(id)?;
        Ok(Bytes::from_string(source))
    }

    #[doc = " Try to access the font with the given index in the font book."]
    #[doc = ""]
    #[doc = " Note that the index is not guaranteed to be in bounds of the font book"]
    #[doc = " returned by this world\'s `book()` function. This is the case because"]
    #[doc = " this function may be invoked with indices from an outdated or different"]
    #[doc = " font book during incremental compilation validation."]
    fn font(&self, index: usize) -> Option<Font> {
        None
    }

    #[doc = " Get the current date."]
    #[doc = ""]
    #[doc = " If no offset is specified, the local date should be chosen. Otherwise,"]
    #[doc = " the UTC date should be chosen with the corresponding offset."]
    #[doc = ""]
    #[doc = " If this function returns `None`, Typst\'s `datetime` function will"]
    #[doc = " return an error."]
    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        let now = Timestamp::now();

        let off = match offset {
            None => self.offset,
            Some(h) => {
                Offset::from_hours(h.hours() as i8).expect("jiff generated invalid timezone offset")
            }
        };

        let date = off.to_datetime(now).date();
        Datetime::from_ymd(
            date.year().into(),
            date.month().cast_unsigned(),
            date.day().cast_unsigned(),
        )
    }
}
