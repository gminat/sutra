pub mod compiler;
pub mod doc;
pub mod explorer;

use std::sync::Arc;

use sutra_core::{Pane, Workspace, WorkspaceStoreFields};
use sutra_files::Files;
use sutra_typst::SharedResources;
use zgui::{prelude::*, reactive::Store, tokio::watch_signal};

use crate::{compiler::FilesCtx, doc::DocumentProps, explorer::ExplorerProps};

pub type Ws = Store<sutra_core::Workspace>;

const SHEET: &str = css!(
    ":root { background: white; color: black }"
    ".app { height: 100%; }"
    ".main { flex: 1 1 auto; min-width: 0; display: flex; flex-direction: column; }"
);

pub fn launch(workspace: Workspace) -> Result<(), zgui::Error> {
    let ws = Store::new(workspace);

    app()
        .with_title("sutra")
        .with_size(720.0, 480.0)
        .with_stylesheet(SHEET)
        .run(move || {
            let files = Arc::new(Files::monitoring(ws.root().get_untracked()).expect("files"));
            let snapshot = watch_signal(files.subscribe());
            let resources = SharedResources::global();
            provide_context(FilesCtx { files, snapshot });
            provide_context(ws);
            provide_context(resources);
            view! { App() }
        })
}

#[component]
fn App() -> impl IntoView {
    let ws: Ws = expect_context();

    view! {
        row(class = "app") {
            Explorer()
            box(class = "main") {
                {move || {
                    let pane = ws
                        .active_pane()
                        .get()
                        .and_then(|id| ws.panes().with(|panes| panes.get(&id).cloned()));
                    match pane {
                        Some(Pane::Doc(doc)) => AnyView::new(view! { Document(doc) }),
                        None => AnyView::new(view! { "nothing open" }),
                    }
                }}
            }
        }
    }
}
