use std::{sync::Arc, thread, time::Duration};

use jiff::tz::TimeZone;
use sutra_files::{FileId, Files, FilesSnapshot};
use sutra_typst::{Compiled, Shared, SutraWorld};
use tokio::sync::watch;

use sutra_core::buffer::ViewMode;
use zgui::reactive::ReadSignal;

const DEBOUNCE: Duration = Duration::from_millis(30);

#[derive(Clone)]
pub struct FilesCtx {
    pub files: Arc<Files>,
    pub snapshot: ReadSignal<Arc<FilesSnapshot>>,
}

#[derive(Clone, PartialEq)]
pub struct TypstSettings {
    pub mode: ViewMode,
    pub width: u32,
    pub timezone: TimeZone,
}

#[derive(PartialEq)]
enum Wake {
    Settings,
    Files,
}

pub type CompileResult = sutra_typst::Result<Compiled>;
pub type Output = Option<Arc<CompileResult>>;

#[derive(Clone)]
pub struct Compiler(watch::Sender<TypstSettings>);

impl Compiler {
    pub fn set_mode(&self, mode: ViewMode) {
        self.0
            .send_if_modified(|s| std::mem::replace(&mut s.mode, mode) != mode);
    }

    pub fn set_width(&self, width: u32) {
        self.0
            .send_if_modified(|s| std::mem::replace(&mut s.width, width) != width);
    }

    pub fn set_timezone(&self, timezone: &TimeZone) {
        self.0.send_if_modified(|s| {
            std::mem::replace(&mut s.timezone, timezone.clone()) != *timezone
        });
    }
}

pub fn start_compiler(
    shared: Shared,
    mut files: watch::Receiver<Arc<FilesSnapshot>>,
    user: FileId,
    initial: TypstSettings,
) -> sutra_typst::Result<(Compiler, watch::Receiver<Output>)> {
    let snapshot = files.borrow_and_update().clone();
    let mut world = SutraWorld::new(
        shared,
        snapshot,
        user,
        initial.timezone.clone(),
        initial.mode,
    )?;
    world.set_width(initial.width);

    let (settings_tx, mut settings) = watch::channel(initial);
    let (out_tx, out_rx) = watch::channel(None);

    thread::Builder::new()
        .name(format!("typst compiler #{}", user.0))
        .spawn(move || {
            loop {
                let s = settings.borrow_and_update().clone();
                world.set_mode(s.mode);
                world.set_width(s.width);
                world.set_timezone(s.timezone);

                let snapshot = files.borrow_and_update().clone();
                let result = match world.set_files(snapshot) {
                    Ok(()) => world.compile(),
                    Err(e) => Err(e),
                };
                out_tx.send_replace(Some(Arc::new(result)));

                loop {
                    let call = futures::executor::block_on(async {
                        tokio::select! {
                            r = settings.changed() => r.ok().map(|()| Wake::Settings),
                            r = files.changed() => r.ok().map(|()| Wake::Files),
                        }
                    });
                    let Some(call) = call else {
                        return;
                    };
                    thread::sleep(DEBOUNCE);

                    if call == Wake::Settings || settings.has_changed().unwrap_or(false) {
                        break;
                    }
                    if world.is_stale(&files.borrow()) {
                        break;
                    }
                    files.borrow_and_update();
                }
            }
        })
        .expect("failed to spawn compiler thread");

    Ok((Compiler(settings_tx), out_rx))
}
