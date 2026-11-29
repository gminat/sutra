use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

use jiff::{
    Timestamp,
    tz::{Offset, TimeZone},
};
use sutra_files::{Content, FilesSnapshot};
use thiserror::Error;
use typst::{
    Library, LibraryExt,
    diag::{FileError, FileResult, SourceDiagnostic, Warned},
    ecow::EcoVec,
    foundations::{Bytes, Datetime, Duration},
    syntax::{FileId, PathError, RootedPath, Source, VirtualPath, VirtualRoot, VirtualizeError},
    text::{Font, FontBook},
    utils::LazyHash,
};
use typst_layout::PagedDocument;

use sutra_core::buffer::ViewMode;

const DEFAULT_WIDTH: u32 = 600;

#[derive(Debug, Error)]
pub enum TypstError {
    #[error("invalid path: '{0}'")]
    InvalidPath(#[from] PathError),
    #[error("file is outside the vault: {0}")]
    OutsideVault(#[from] VirtualizeError),
    #[error("unknown file")]
    UnknownFile,
    #[error("files snapshot has no root")]
    NoRoot,
    #[error("compilation error")]
    CompilationError(EcoVec<SourceDiagnostic>),
}

pub type Result<T> = std::result::Result<T, TypstError>;

pub struct Compiled {
    pub doc: PagedDocument,
    pub warnings: EcoVec<SourceDiagnostic>,
}

pub struct SharedResources {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    parsed: Mutex<HashMap<sutra_files::FileId, (u64, Source)>>,
}

pub type Shared = Arc<SharedResources>;

impl SharedResources {
    pub fn global() -> Shared {
        let fonts: Vec<Font> = typst_assets::fonts()
            .flat_map(|data| Font::iter(Bytes::new(data)))
            .collect();

        Arc::new(Self {
            library: LazyHash::new(Library::builder().build()),
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
            parsed: Mutex::default(),
        })
    }
}

pub struct SutraWorld {
    shared: Shared,
    files: Arc<FilesSnapshot>,
    root: Arc<Path>,
    user: sutra_files::FileId,
    user_tid: FileId,
    wrapper_id: FileId,
    wrapper: Source,
    mode: ViewMode,
    width: u32,
    timezone: TimeZone,
    now: OnceLock<Timestamp>,
    deps: Mutex<Deps>,
}

#[derive(Default)]
struct Deps {
    files: HashMap<sutra_files::FileId, u64>,
    missing: HashSet<PathBuf>,
}

impl SutraWorld {
    pub fn new(
        shared: Shared,
        files: Arc<FilesSnapshot>,
        user: sutra_files::FileId,
        timezone: TimeZone,
        mode: ViewMode,
    ) -> Result<Self> {
        let root = files.root().cloned().ok_or(TypstError::NoRoot)?;
        let user_tid = typst_id(&root, &files, user)?;

        let wrapper_id = FileId::unique(RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new("/__sutra_wrapper.typ")?,
        ));
        let wrapper = Source::new(wrapper_id, wrapper_text(user_tid, DEFAULT_WIDTH));

        Ok(Self {
            shared,
            files,
            root,
            user,
            user_tid,
            wrapper_id,
            wrapper,
            mode,
            width: DEFAULT_WIDTH,
            timezone,
            now: OnceLock::new(),
            deps: Mutex::new(Deps::default()),
        })
    }

    pub fn set_files(&mut self, files: Arc<FilesSnapshot>) -> Result<()> {
        let tid = typst_id(&self.root, &files, self.user)?;
        self.files = files;
        if tid != self.user_tid {
            self.user_tid = tid;
            self.rewrite_wrapper();
        }
        Ok(())
    }

    pub fn is_stale(&self, snap: &FilesSnapshot) -> bool {
        let deps = self.deps.lock().unwrap();
        if deps.files.is_empty() && deps.missing.is_empty() {
            return true;
        }
        deps.files
            .iter()
            .any(|(id, rev)| snap.rev_of(*id) != Some(*rev))
            || deps.missing.iter().any(|p| snap.id_of(p).is_some())
    }

    pub fn set_mode(&mut self, mode: ViewMode) {
        self.mode = mode;
    }

    pub fn set_width(&mut self, width: u32) {
        if width != self.width {
            self.width = width;
            self.rewrite_wrapper();
        }
    }

    pub fn set_timezone(&mut self, timezone: TimeZone) {
        self.timezone = timezone;
    }

    pub fn compile(&mut self) -> Result<Compiled> {
        self.now = OnceLock::new();
        *self.deps.lock().unwrap() = Deps::default();

        let Warned { output, warnings } = typst::compile::<PagedDocument>(&*self);
        comemo::evict(10);

        output
            .map(|doc| Compiled { doc, warnings })
            .map_err(TypstError::CompilationError)
    }

    fn rewrite_wrapper(&mut self) {
        self.wrapper
            .replace(&wrapper_text(self.user_tid, self.width));
    }

    fn lookup(&self, id: FileId) -> FileResult<(sutra_files::FileId, &sutra_files::File)> {
        if *id.root() != VirtualRoot::Project {
            return Err(FileError::NotFound(id.vpath().get_without_slash().into()));
        }
        let path = id.vpath().realize(&self.root).map_err(FileError::Realize)?;

        let found = self
            .files
            .id_of(&path)
            .and_then(|our| self.files.get(our).map(|f| (our, f)));

        let mut deps = self.deps.lock().unwrap();
        if let Some((our, file)) = found {
            deps.files.insert(our, file.rev);
            Ok((our, file))
        } else {
            deps.missing.insert(path.clone());
            Err(FileError::NotFound(path))
        }
    }
}

impl typst::World for SutraWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.shared.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.shared.book
    }

    fn main(&self) -> FileId {
        match self.mode {
            ViewMode::Preview => self.wrapper_id,
            _ => self.user_tid,
        }
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.wrapper_id {
            return Ok(self.wrapper.clone());
        }
        let (our, file) = self.lookup(id)?;

        let mut parsed = self.shared.parsed.lock().unwrap();
        if let Some((rev, src)) = parsed.get(&our)
            && *rev == file.rev
            && src.id() == id
        {
            return Ok(src.clone());
        }

        let text = match &file.content {
            Content::Buffer(rope) => rope.to_string(),
            Content::Disk(bytes) => std::str::from_utf8(bytes)
                .map_err(|_| FileError::InvalidUtf8)?
                .to_owned(),
        };

        let src = match parsed.remove(&our) {
            Some((_, mut src)) if src.id() == id => {
                src.replace(&text);
                src
            }
            _ => Source::new(id, text),
        };
        parsed.insert(our, (file.rev, src.clone()));
        Ok(src)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.wrapper_id {
            return Ok(Bytes::from_string(self.wrapper.clone()));
        }
        let (_, file) = self.lookup(id)?;
        Ok(match &file.content {
            Content::Disk(bytes) => Bytes::new(bytes.clone()),
            Content::Buffer(rope) => Bytes::from_string(rope.to_string()),
        })
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.shared.fonts.get(index).cloned()
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        let now = *self.now.get_or_init(Timestamp::now);

        let off = match offset {
            None => self.timezone.to_offset(now),
            Some(d) => Offset::from_seconds(d.seconds() as i32).ok()?,
        };

        let date = off.to_datetime(now).date();
        Datetime::from_ymd(
            date.year().into(),
            date.month().cast_unsigned(),
            date.day().cast_unsigned(),
        )
    }
}

fn typst_id(root: &Path, files: &FilesSnapshot, user: sutra_files::FileId) -> Result<FileId> {
    let file = files.get(user).ok_or(TypstError::UnknownFile)?;
    let vpath = VirtualPath::virtualize(root, &file.path)?;
    Ok(FileId::new(RootedPath::new(VirtualRoot::Project, vpath)))
}

fn wrapper_text(user: FileId, width: u32) -> String {
    let path = user
        .vpath()
        .get_with_slash()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    format!("#set page(width: {width}pt, height: auto, margin: 0pt)\n#include \"{path}\"\n")
}
