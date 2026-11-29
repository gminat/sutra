use sutra_core::{Document, WorkspaceStoreFields};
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
    let FilesCtx { files, snapshot } = expect_context();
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
    let model = Model::new(initial);
    let compiled = watch_signal(out_rx);

    let updating = RenderEffect::new(move |prev: Option<()>| {
        let rope = model.rope();
        if prev.is_some() {
            files.update(|s| s.set_buffer(doc.file_id, rope));
        }
    });
    on_cleanup_local(move || drop(updating));

    AnyView::new(view! {
        Zurich(model)
    })
}
