pub mod compiler;
pub mod doc;

use std::sync::Arc;

use sutra_engine::{Workspace, WorkspaceStoreFields};
use sutra_files::Files;
use sutra_typst::SharedResources;
use zgui::{prelude::*, reactive::Store, tokio::watch_signal};

use crate::compiler::FilesCtx;

pub type Ws = Store<sutra_engine::Workspace>;

pub fn launch(workspace: Workspace) -> Result<(), zgui::Error> {
    let ws = Store::new(workspace);

    app()
        .with_title("sutra")
        .with_size(720.0, 480.0)
        .run(move || {
            let files = Arc::new(Files::monitoring(ws.root().get()).expect("files"));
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
        for item in move || ws.panes().get(), key = |(id, _)| *id {
            "Pane!"
        }
    }
}
