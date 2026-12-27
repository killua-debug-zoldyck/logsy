//! What the Events chart shows while it counts, and cancelling the count.
//! It is here and not with the other UI tests because the count has to wait
//! for the click: a count that ends first leaves no Cancel to press.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, vec2};
use logsy_parser::BuiltinProfile;

use super::{MainView, NEUTRAL_VIOLET, apply_tokens};
use crate::{FrequencyStage, ReadingChoice, RecentList, UpdateSignal, Workbench, WorkbenchConfig};

const DEADLINE: Duration = Duration::from_secs(20);

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A folder with one log of three events, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let name = format!("logsy-app-count-cancel-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        must(fs::create_dir(&path));
        let lines = [
            "2026-03-01 09:00:00.000 INFO a\n",
            "2026-03-01 09:00:01.000 WARN b\n",
            "2026-03-01 09:00:02.000 ERROR c\n",
        ];
        must(fs::write(path.join("app.log"), lines.concat()));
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

/// Draws frames until `done` holds for what is drawn.
fn draw_until(
    ctx: &Context,
    main: &mut MainView,
    what: &str,
    done: impl Fn(&MainView, &[(Rect, String)]) -> bool,
) -> Vec<(Rect, String)> {
    let started = Instant::now();
    loop {
        let texts = draw(ctx, main, Vec::new());
        if done(main, &texts) {
            return texts;
        }
        assert!(started.elapsed() < DEADLINE, "no {what}: {texts:?}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn generic_in_utc() -> ReadingChoice {
    let mut choice = ReadingChoice {
        time_zone: Some("UTC".to_owned()),
        ..ReadingChoice::default()
    };
    choice.set_builtin(Some(BuiltinProfile::GenericText));
    choice
}

fn stage(main: &MainView) -> Option<FrequencyStage> {
    main.workbench().frequency().map(|one| one.stage().clone())
}

fn shows(texts: &[(Rect, String)], wanted: &str) -> bool {
    texts.iter().any(|(_, text)| text == wanted)
}

#[test]
fn progress_and_cancel_are_shown() {
    let folder = Folder::new();
    let ctx = Context::default();
    apply_tokens(&ctx, &NEUTRAL_VIOLET);
    let signal = Arc::new(UpdateSignal::new(|| {}));
    let workbench = must(Workbench::start(
        WorkbenchConfig::default(),
        Arc::clone(&signal),
    ));
    let recent = must(RecentList::start(None, signal));
    let mut main = MainView::new(workbench, recent, NEUTRAL_VIOLET);
    must(
        main.workbench_mut()
            .session_mut()
            .open(&folder.0.join("app.log")),
    );
    draw_until(&ctx, &mut main, "open log", |main, _| {
        let sources = main.workbench().session().sources();
        sources.iter().all(|source| source.file().is_some())
    });
    let source = main.workbench().session().sources()[0].id();
    must(main.workbench_mut().set_reading(source, generic_in_utc()));

    // The count waits behind the held task until the click has landed.
    let held = main.workbench_mut().hold_count_worker();
    main.workbench_mut().show_frequency();
    let texts = draw_until(&ctx, &mut main, "count with Cancel", |_, texts| {
        let counting = texts.iter().any(|(_, text)| text.starts_with("Counting"));
        counting && shows(texts, "Cancel")
    });
    assert_eq!(stage(&main), Some(FrequencyStage::Counting));
    let cancel = texts.iter().find(|(_, text)| text == "Cancel");
    let Some((place, _)) = cancel else {
        panic!("no Cancel: {texts:?}");
    };
    let at = place.center();
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    draw(&ctx, &mut main, vec![Event::PointerMoved(at)]);
    draw(&ctx, &mut main, vec![button(true)]);
    draw(&ctx, &mut main, vec![button(false)]);
    assert_eq!(stage(&main), Some(FrequencyStage::Cancelled));

    // Once the worker goes on, nothing of the cancelled count comes back.
    drop(held);
    let texts = draw_until(&ctx, &mut main, "cancelled count", |_, texts| {
        shows(texts, "Counting was cancelled.") && shows(texts, "Count again")
    });
    for _ in 0..50 {
        draw(&ctx, &mut main, Vec::new());
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(stage(&main), Some(FrequencyStage::Cancelled), "{texts:?}");
    must(main.shutdown());
}
