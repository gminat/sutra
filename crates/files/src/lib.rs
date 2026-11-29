use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use bytes::Bytes;
use notify::{
    Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher,
    event::{ModifyKind, RenameMode},
};
use ropey::Rope;
use thiserror::Error;
use tokio::sync::watch;
use walkdir::WalkDir;

const DEBOUNCE: Duration = Duration::from_millis(50);

#[derive(Clone)]
pub struct File {
    pub path: Arc<Path>,
    pub rev: u64,
    pub content: Content,
}

#[derive(Clone)]
pub enum Content {
    Buffer(Rope),
    Disk(Bytes),
}

impl File {
    pub fn buffer(path: Arc<Path>, rope: Rope) -> Self {
        File {
            path,
            rev: 0,
            content: Content::Buffer(rope),
        }
    }

    pub fn disk(path: Arc<Path>, bytes: Bytes) -> Self {
        File {
            path,
            rev: 0,
            content: Content::Disk(bytes),
        }
    }
}

#[repr(C)]
#[derive(Clone, Debug, Copy, PartialEq, Eq, Hash)]
pub struct FileId(pub u32);

static COUNTER: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Default)]
pub struct FilesSnapshot {
    root: Option<Arc<Path>>,
    by_id: imbl::HashMap<FileId, File>,
    by_path: imbl::HashMap<Arc<Path>, FileId>,
}

impl FilesSnapshot {
    pub fn scan(root: &Path) -> FilesSnapshot {
        let mut snap = FilesSnapshot {
            root: Some(root.into()),
            ..Default::default()
        };
        for entry in walk_files(root) {
            let _ = snap.load_disk(entry.into());
        }
        snap
    }

    pub fn root(&self) -> Option<&Arc<Path>> {
        self.root.as_ref()
    }

    pub fn get(&self, id: FileId) -> Option<&File> {
        self.by_id.get(&id)
    }

    pub fn id_of(&self, path: &Path) -> Option<FileId> {
        self.by_path.get(path).copied()
    }

    pub fn iter(&self) -> impl Iterator<Item = (FileId, &File)> {
        self.by_id.iter().map(|(id, f)| (*id, f))
    }

    pub fn rev_of(&self, id: FileId) -> Option<u64> {
        self.by_id.get(&id).map(|f| f.rev)
    }

    pub fn load_disk(&mut self, path: Arc<Path>) -> Result<FileId> {
        if let Some(&id) = self.by_path.get(&path) {
            return Ok(id);
        }
        let contents = std::fs::read(&path)?;
        Ok(self.insert_new(path, Content::Disk(Bytes::from(contents))))
    }

    pub fn open_buffer(&mut self, id: FileId, rope: Rope) -> bool {
        if let Some(f) = self.by_id.get_mut(&id) {
            f.content = Content::Buffer(rope);
        }
        false
    }

    pub fn set_buffer(&mut self, id: FileId, rope: Rope) -> bool {
        match self.by_id.get_mut(&id) {
            Some(f) => {
                f.content = Content::Buffer(rope);
                f.rev += 1;
                true
            }
            None => false,
        }
    }

    pub fn close_buffer(&mut self, id: FileId) -> bool {
        let Some(f) = self.by_id.get_mut(&id) else {
            return false;
        };
        if let Ok(bytes) = std::fs::read(&f.path) {
            f.content = Content::Disk(Bytes::from(bytes));
            f.rev += 1;
            true
        } else {
            let path = f.path.clone();
            self.by_id.remove(&id);
            self.by_path.remove(&path);
            true
        }
    }

    fn apply_batch(&mut self, events: Vec<Event>) -> bool {
        let paired: std::collections::HashSet<usize> = events
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    EventKind::Modify(ModifyKind::Name(RenameMode::Both))
                )
            })
            .filter_map(notify::Event::tracker)
            .collect();

        let mut changed = false;
        for ev in events {
            let half = matches!(
                ev.kind,
                EventKind::Modify(ModifyKind::Name(RenameMode::From | RenameMode::To))
            );
            if half && ev.tracker().is_some_and(|t| paired.contains(&t)) {
                continue;
            }
            changed |= self.apply(&ev);
        }
        changed
    }

    pub fn open(&mut self, id: FileId) -> Option<Rope> {
        let f = self.by_id.get_mut(&id)?;
        match &f.content {
            Content::Buffer(rope) => Some(rope.clone()),
            Content::Disk(bytes) => {
                let rope = Rope::from_str(std::str::from_utf8(bytes).ok()?);
                f.content = Content::Buffer(rope.clone());
                Some(rope)
            }
        }
    }

    fn apply(&mut self, ev: &Event) -> bool {
        let mut changed = false;
        match ev.kind {
            EventKind::Modify(ModifyKind::Name(RenameMode::Both)) if ev.paths.len() == 2 => {
                changed |= self.rename(&ev.paths[0], &ev.paths[1]);
            }
            EventKind::Modify(ModifyKind::Name(RenameMode::From)) | EventKind::Remove(_) => {
                for p in &ev.paths {
                    changed |= self.remove_tree(p);
                }
            }
            EventKind::Create(_)
            | EventKind::Modify(
                ModifyKind::Name(_) | ModifyKind::Data(_) | ModifyKind::Any | ModifyKind::Other,
            ) => {
                for p in &ev.paths {
                    changed |= self.refresh(p);
                }
            }
            _ => {}
        }
        changed
    }

    fn refresh(&mut self, path: &Path) -> bool {
        if self.is_ignored(path) {
            return false;
        }
        match std::fs::metadata(path) {
            Err(_) => self.remove_tree(path),
            Ok(m) if m.is_dir() => {
                let mut changed = false;
                for file in walk_files(path) {
                    changed |= self.refresh_file(&file);
                }
                changed
            }
            Ok(m) if m.is_file() => self.refresh_file(path),
            Ok(_) => false,
        }
    }

    fn refresh_file(&mut self, path: &Path) -> bool {
        let Ok(bytes) = std::fs::read(path) else {
            return self.remove_tree(path);
        };
        let bytes = Bytes::from(bytes);

        let Some(id) = self.id_of(path) else {
            self.insert_new(path.into(), Content::Disk(bytes));
            return true;
        };
        self.replace_disk_content(id, bytes)
    }

    fn replace_disk_content(&mut self, id: FileId, bytes: Bytes) -> bool {
        let Some(f) = self.by_id.get_mut(&id) else {
            return false;
        };
        let unchanged = match &f.content {
            Content::Buffer(_) => true,
            Content::Disk(old) => *old == bytes,
        };
        if unchanged {
            return false;
        }
        f.content = Content::Disk(bytes);
        f.rev += 1;
        true
    }

    fn rename(&mut self, from: &Path, to: &Path) -> bool {
        if self.is_ignored(to) {
            return self.remove_tree(from);
        }

        let moved: Vec<(Arc<Path>, FileId)> = self
            .by_path
            .iter()
            .filter(|(p, _)| p.starts_with(from))
            .map(|(p, id)| (p.clone(), *id))
            .collect();

        if moved.is_empty() {
            return self.refresh(to);
        }

        for (old, id) in moved {
            let rel = old.strip_prefix(from).expect("filtered by starts_with");
            let new: Arc<Path> = if rel.as_os_str().is_empty() {
                to.into()
            } else {
                to.join(rel).into()
            };

            self.by_path.remove(&old);

            if let Some(existing) = self.id_of(&new) {
                if let Some(tmp) = self.by_id.remove(&id)
                    && let Content::Disk(bytes) = tmp.content
                {
                    self.replace_disk_content(existing, bytes);
                }
            } else {
                if let Some(f) = self.by_id.get_mut(&id) {
                    f.path = new.clone();
                    f.rev += 1;
                }
                self.by_path.insert(new, id);
            }
        }

        true
    }

    fn remove_tree(&mut self, path: &Path) -> bool {
        let gone: Vec<(Arc<Path>, FileId)> = self
            .by_path
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, id)| (p.clone(), *id))
            .collect();

        let mut changed = false;
        for (p, id) in gone {
            let is_buffer = matches!(
                self.by_id.get(&id).map(|f| &f.content),
                Some(Content::Buffer(_))
            );
            if is_buffer {
                continue;
            }
            self.by_path.remove(&p);
            self.by_id.remove(&id);
            changed = true;
        }
        changed
    }

    fn is_ignored(&self, path: &Path) -> bool {
        let rel = match &self.root {
            Some(root) => path.strip_prefix(root).unwrap_or(path),
            None => path,
        };
        rel.components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
    }

    fn insert_new(&mut self, path: Arc<Path>, content: Content) -> FileId {
        let id = FileId(COUNTER.fetch_add(1, Ordering::Relaxed));
        self.by_id.insert(
            id,
            File {
                path: path.clone(),
                rev: 0,
                content,
            },
        );
        self.by_path.insert(path, id);
        id
    }
}

pub struct Files {
    tx: Arc<watch::Sender<Arc<FilesSnapshot>>>,
    _watcher: RecommendedWatcher,
}

impl Files {
    pub fn monitoring(root: impl AsRef<Path>) -> Result<Self> {
        let root = std::fs::canonicalize(root)?;
        let (tx, _) = watch::channel(Arc::new(FilesSnapshot::scan(&root)));
        let tx = Arc::new(tx);

        let (ev_tx, ev_rx) = mpsc::channel::<notify::Result<Event>>();
        let mut watcher = notify::recommended_watcher(move |res| {
            let _ = ev_tx.send(res);
        })?;
        watcher.watch(&root, RecursiveMode::Recursive)?;

        let thread_tx = tx.clone();
        thread::Builder::new()
            .name("files-watcher".into())
            .spawn(move || {
                while let Ok(first) = ev_rx.recv() {
                    let mut batch = vec![first];
                    let deadline = Instant::now() + DEBOUNCE;
                    while let Ok(ev) =
                        ev_rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    {
                        batch.push(ev);
                    }

                    let events: Vec<Event> = batch
                        .drain(..)
                        .filter_map(|ev| ev.map_err(|e| eprintln!("file watcher error: {e}")).ok())
                        .collect();

                    thread_tx.send_if_modified(|snap| Arc::make_mut(snap).apply_batch(events));
                }
            })?;

        Ok(Files {
            tx,
            _watcher: watcher,
        })
    }

    pub fn open(&self, id: FileId) -> Option<Rope> {
        let mut out = None;
        self.tx.send_if_modified(|snap| {
            out = Arc::make_mut(snap).open(id);
            false
        });
        out
    }

    pub fn subscribe(&self) -> watch::Receiver<Arc<FilesSnapshot>> {
        self.tx.subscribe()
    }

    pub fn current(&self) -> Arc<FilesSnapshot> {
        self.tx.borrow().clone()
    }

    pub fn update(&self, f: impl FnOnce(&mut FilesSnapshot) -> bool) {
        self.tx.send_if_modified(|snap| f(Arc::make_mut(snap)));
    }
}

fn walk_files(root: &Path) -> impl Iterator<Item = std::path::PathBuf> {
    WalkDir::new(root)
        .min_depth(0)
        .into_iter()
        .filter_entry(move |e| e.depth() == 0 || !is_hidden(e.path()))
        .filter_map(std::result::Result::ok)
        .filter(|e| e.file_type().is_file())
        .map(walkdir::DirEntry::into_path)
}

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

pub type Result<T> = std::result::Result<T, FileError>;

#[derive(Debug, Error)]
pub enum FileError {
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("watch error: {0}")]
    Watch(#[from] notify::Error),
}
