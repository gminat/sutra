use sutra_engine::{Doc, WorkspaceStoreFields};
use sutra_files::Files;
use sutra_typst::Shared;
use zgui::{prelude::*, reactive::Store, tokio::watch_signal};

use crate::{
    Ws,
    compiler::{FilesCtx, TypstSettings, start_compiler},
};

#[component]
pub fn Document(doc: Store<Doc>) -> impl IntoView {
    let ws: Ws = expect_context();
    let FilesCtx { files, .. } = expect_context();
    let shared: Shared = expect_context();

    let doc_ = doc.get_untracked();
    let (compiler, out_rx) = start_compiler(
        shared.clone(),
        files.subscribe(),
        doc_.file_id,
        TypstSettings {
            mode: doc_.mode,
            width: 600,
            timezone: ws.settings().get_untracked().timezone,
        },
    )
    .unwrap();
    provide_context(compiler);

    let compiled = watch_signal(out_rx);
    view! {}
}
