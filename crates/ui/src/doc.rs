use ropey::LineType;
use sutra_core::{Document, WorkspaceStoreFields};
use sutra_engine::Buffer;
use sutra_typst::Shared;
use sutra_zurich::{Model, ui::ZurichProps};
use zgui::{prelude::*, reactive::RenderEffect, tokio::watch_signal};

use crate::{
    Ws,
    compiler::{FilesCtx, TypstSettings, start_compiler},
};

#[component]
pub fn Document(doc: Document) -> impl IntoView {
    let ws: Ws = expect_context();
    let FilesCtx { files, .. } = expect_context();
    let shared: Shared = expect_context();

    let (compiler, out_rx) = start_compiler(
        shared.clone(),
        files.subscribe(),
        doc.file_id,
        TypstSettings {
            mode: doc.mode,
            width: 600,
            timezone: ws.settings().get_untracked().timezone,
        },
    )
    .unwrap();
    provide_context(compiler);

    let Some(initial) = files.open(doc.file_id) else {
        return AnyView::new(view! { "can't open this file" });
    };
    let buffer = Buffer::from_rope(initial, LineType::Unicode);
    let model = Model::new(buffer);
    let compiled = watch_signal(out_rx);

    AnyView::new(view! {
        Zurich(model)
    })
}
