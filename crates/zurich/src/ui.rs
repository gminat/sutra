use sutra_engine::Buffer;
use zgui::prelude::*;

use crate::Model;

style! { ZurichSheet =>
    ":scope {
        display: block;
        flex: 1 1 auto;
        align-self: stretch;
        min-width: 0;
        min-height: 0;
    }"
    ":scope .line {
        white-space: pre;
        min-height: 1.5em;
    }"
}

#[component]
pub fn Zurich(
    model: Model,
    #[prop(into, optional)] width: Option<String>,
    #[prop(into, optional)] height: Option<String>,
) -> impl IntoView {
    install_stylesheet(ZurichSheet::CLASS, ZurichSheet::CSS);
    let flex = (width.is_some() || height.is_some()).then(|| "0 0 auto".to_owned());

    view! {
        box(
            class = ZurichSheet::CLASS,
            style:width = width,
            style:height = height,
            style:flex = flex,
        ) {
            for line in move || lines(&model.buf.get_value()), key = |line: &(usize, String)| line.clone() {
                box(class = "line") { {line.1} }
            }
        }
    }
}

fn lines(buffer: &Buffer) -> Vec<(usize, String)> {
    buffer
        .lines()
        .map(|line| buffer.trim_line(line).to_string())
        .enumerate()
        .collect()
}
