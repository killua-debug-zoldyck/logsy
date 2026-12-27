//! What the tab of a folder shows while it is being opened, and cancelling it.
//! It is here and not with the other UI tests because it has to stop the
//! session in the middle.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, pos2, vec2,
};
use logsy_platform::WalkOptions;

use super::{MainView, NEUTRAL_VIOLET, apply_tokens};
use crate::session::held_session;
use crate::{RecentList, UpdateSignal, Workbench, WorkbenchConfig};

const DEADLINE: Duration = Duration::from_secs(20);

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A folder of three logs, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let name = format!("logsy-app-folder-progress-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        must(fs::create_dir(&path));
        for name in ["1.log", "2.log", "3.log"] {
            must(fs::write(path.join(name), ""));
        }
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Draws one frame, and returns each text with its place.
fn draw(ctx: &Context, main: &mut MainView, events: Vec<Event>) -> Vec<(Rect, String)> {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
        events,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| main.draw(ui));
    output.textures_delta.clear();
    let shapes = output.shapes.iter();
    let texts = shapes.filter_map(|clipped| match &clipped.shape {
        Shape::Text(text) => {
            let place = Rect::from_min_size(text.pos, text.galley.size());
            Some((place, text.galley.text().to_owned()))
        }
        _ => None,
    });
    texts.collect()
}

#[test]
fn the_tab_of_a_folder_shows_its_progress_and_cancel_opens_nothing() {
    let folder = Folder::new();
    let ctx = Context::default();
    apply_tokens(&ctx, &NEUTRAL_VIOLET);
    let signal = Arc::new(UpdateSignal::new(|| {}));
    let mut workbench = must(Workbench::start(
        WorkbenchConfig::default(),
        Arc::clone(&signal),
    ));
    let (session, release) = must(held_session());
    *workbench.session_mut() = session;
    let recent = must(RecentList::start(None, signal));
    let mut main = MainView::new(workbench, recent, NEUTRAL_VIOLET);
    let session = main.workbench_mut().session_mut();
    must(session.open_folder(&folder.0, WalkOptions::default()));

    let started = Instant::now();
    let texts = loop {
        let texts = draw(&ctx, &mut main, Vec::new());
        if texts.iter().any(|(_, text)| text == "1 of 3 files") {
            break texts;
        }
        assert!(started.elapsed() < DEADLINE, "no progress: {texts:?}");
        std::thread::sleep(Duration::from_millis(1));
    };
    let cancel = texts.iter().find(|(_, text)| text == "Cancel");
    let at = cancel.map_or(pos2(0.0, 0.0), |(place, _)| place.center());
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    draw(&ctx, &mut main, vec![Event::PointerMoved(at)]);
    draw(&ctx, &mut main, vec![button(true)]);
    draw(&ctx, &mut main, vec![button(false)]);
    assert!(main.workbench().session().tabs().is_empty());
    drop(release);
    // What was opened is closed again: Windows refuses to rename a folder with
    // an open file in it.
    let moved = folder.0.with_extension("moved");
    while fs::rename(&folder.0, &moved).is_err() {
        draw(&ctx, &mut main, Vec::new());
        assert!(started.elapsed() < DEADLINE, "a file stays open");
        std::thread::sleep(Duration::from_millis(1));
    }
    must(fs::rename(&moved, &folder.0));
    let texts = draw(&ctx, &mut main, Vec::new());
    assert!(texts.iter().any(|(_, text)| text == "Open a log"));
    must(main.shutdown());
}
