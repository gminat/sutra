use std::{path::Path, sync::Arc};

use sutra_core::{Document, Pane, WorkspaceStoreFields};
use sutra_files::{FileId, FilesSnapshot};
use zgui::prelude::*;

use crate::{Ws, compiler::FilesCtx};

style! { ExplorerSheet =>
    ":scope {
        width: 240px;
        height: 100%;
        flex: none;
        background: #f5f5f4;
        border-right: 1px solid #e2e2e0;
        font-size: 13px;
        line-height: 1.4;
    }"
    ":scope .header {
        padding: 12px 16px 8px;
        font-size: 11px;
        font-weight: 600;
        letter-spacing: 0.08em;
        color: #8a8a87;
    }"
    ":scope .list {
        flex: 1 1 auto;
        min-height: 0;
        padding: 0 6px 8px;
    }"
    ":scope .entry {
        padding: 3px 10px;
        border-radius: 5px;
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }"
    ":scope .entry:hover { background: #e8e8e6; }"
    ":scope .dir { color: #9a9a97; }"
}

#[component]
pub fn Explorer() -> impl IntoView {
    let ws: Ws = expect_context();
    let FilesCtx { snapshot, .. } = expect_context();
    install_stylesheet(ExplorerSheet::CLASS, ExplorerSheet::CSS);

    view! {
        column(class = ExplorerSheet::CLASS) {
            box(class = "header") { "EXPLORER" }
            scroll(class = "list") {
                for entry in move || entries(&snapshot.get()), key = |e: &Entry| e.id {
                    {entry_row(ws, entry)}
                }
            }
        }
    }
}

fn entry_row(ws: Ws, entry: Entry) -> impl IntoView {
    let Entry { id, dir, name } = entry;
    let shown = name.clone();

    view! {
        control(
            class = "entry",
            on:click = move |_| {
                let doc = Document::new(id, name.clone());
                if let Some(pane) = ws.try_update(|w| w.add_pane(Pane::Doc(doc))) {
                    ws.active_pane().set(Some(pane));
                }
            },
        ) {
            text(class = "dir") { {dir} }
            text(class = "name") { {shown} }
        }
    }
}

#[derive(Clone)]
struct Entry {
    id: FileId,
    dir: String,
    name: String,
}

fn entries(snap: &Arc<FilesSnapshot>) -> Vec<Entry> {
    let root = snap.root().map(|r| &**r);
    let mut entries: Vec<_> = snap
        .iter()
        .map(|(id, file)| {
            let rel = root
                .and_then(|r| file.path.strip_prefix(r).ok())
                .unwrap_or(&file.path);
            let name = rel
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            let dir = rel
                .parent()
                .filter(|p| *p != Path::new(""))
                .map_or_else(String::new, |p| format!("{}/", p.to_string_lossy()));
            Entry { id, dir, name }
        })
        .collect();
    entries.sort_by(|a, b| (&a.dir, &a.name).cmp(&(&b.dir, &b.name)));
    entries
}
