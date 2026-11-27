use sutra_engine::Workspace;
use zgui::{prelude::*, reactive::Store};

pub type UiResult<T> = Result<T, zgui::Error>;

pub fn launch(workspace: Workspace) -> UiResult<()>  {
    let ws = Store::new(workspace);
    app()
        .with_title("sutra")
        .with_size(720.0, 480.0)
        .run(move || {
            provide_context(ws);
            view! { App() }
        })
}

#[component]
fn App() -> impl IntoView {
    view! {
        
    }
}
