//! A real file in the whole window, without a window: the window's content is
//! drawn by egui alone, with made-up input.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    Context, Event, FullOutput, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, Rect,
    TouchPhase, Vec2, pos2, vec2,
};
use logsy_app::ui::{MainView, NEUTRAL_VIOLET, apply_tokens};
use logsy_app::{
    FrequencyStage, MetricsStage, PreviewStage, ProfileFileStage, RecentList, TimelineStage,
    UpdateSignal, Workbench, WorkbenchConfig,
};

use crate::support::{Folder, frame, input, must, texts};

/// A hit means that something never happens, not that the machine is slow.
const DEADLINE: Duration = Duration::from_secs(10);

/// The file with the recent files of a window, in a subfolder of its folder, so
/// that opening the folder does not open it.
pub const RECENT: &str = r"logsy state\recent.toml";

/// The content of the window, and a folder for its logs.
pub struct Window {
    pub ctx: Context,
    // Before the folder: what it has open is in there, and it may still store
    // its recent files.
    pub main: MainView,
    pub folder: Folder,
    /// Of the window, in points.
    pub size: Vec2,
}

impl Window {
    pub fn new() -> Self {
        Self::with_config(WorkbenchConfig::default())
    }

    pub fn with_config(config: WorkbenchConfig) -> Self {
        Self::start(config, Folder::new())
    }

    /// A window on a folder that another one had, as after a restart.
    pub fn in_folder(folder: Folder) -> Self {
        Self::start(WorkbenchConfig::default(), folder)
    }

    fn start(config: WorkbenchConfig, folder: Folder) -> Self {
        let ctx = Context::default();
        apply_tokens(&ctx, &NEUTRAL_VIOLET);
        let signal = Arc::new(UpdateSignal::new(|| {}));
        let workbench = must(Workbench::start(config, Arc::clone(&signal)));
        let place = folder.0.join(RECENT);
        if let Some(parent) = place.parent() {
            must(fs::create_dir_all(parent));
        }
        // Never the list of the person who runs the tests.
        let recent = must(RecentList::start(Some(place), signal));
        let mut window = Self {
            ctx,
            main: MainView::new(workbench, recent, NEUTRAL_VIOLET),
            folder,
            size: vec2(1000.0, 700.0),
        };
        // The sources sidebar is closed with its key, as a user can, so that
        // the log starts at the left edge where the tests of the log look for
        // it. The tests of the sidebar open it (`sources_sidebar.rs`).
        window.send(vec![key_with(Key::E, Modifiers::CTRL | Modifiers::SHIFT)]);
        window
    }

    /// Opens the sources sidebar, which the window starts with closed.
    pub fn open_sidebar(&mut self) {
        self.send(vec![key_with(Key::E, Modifiers::CTRL | Modifiers::SHIFT)]);
    }

    /// A window that shows the start of a log with `contents`. A new tab shows
    /// its end and follows it.
    pub fn showing(contents: &[u8]) -> Self {
        Self::new().then_showing(contents)
    }

    /// This window with the start of a log that has `contents`.
    pub fn then_showing(mut self, contents: &[u8]) -> Self {
        let path = self.log("app.log", contents);
        self.main.open(&[path]);
        self.settle();
        self.act(vec![key(Key::Home)]);
        self
    }

    pub fn log(&self, name: &str, contents: &[u8]) -> PathBuf {
        let path = self.folder.0.join(name);
        must(fs::write(&path, contents));
        path
    }

    /// Draws one frame with these events.
    pub fn send(&mut self, events: Vec<Event>) -> FullOutput {
        let main = &mut self.main;
        let mut input = input(events);
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, self.size));
        frame(&self.ctx, input, |ui| main.draw(ui))
    }

    /// Draws frames until nothing changes any more.
    pub fn settle(&mut self) -> FullOutput {
        let mut before = Vec::new();
        let mut quiet = 0;
        let started = Instant::now();
        loop {
            let output = self.send(Vec::new());
            let drawn = texts(&output);
            let is_busy = drawn.iter().any(|(_, text)| {
                text == "..."
                    || text == "Looking for it."
                    || text.starts_with("Opening")
                    || text.contains("so far")
                    || text.contains("Looking at the file")
            });
            let view = self.main.workbench_mut().view();
            let is_busy = is_busy || view.is_some_and(|view| view.rows.is_waiting());
            // Tests read the stored list, which a task writes, and the state of
            // its files, which another one finds.
            // A task reads the timeline or the texts of its rows.
            let timeline = self.main.workbench().timeline();
            let is_busy = is_busy
                || timeline.is_some_and(|one| {
                    one.stage() == &TimelineStage::Building || one.is_reading_texts()
                });
            let counting = self.main.workbench().frequency();
            let is_busy =
                is_busy || counting.is_some_and(|one| one.stage() == &FrequencyStage::Counting);
            let charting = self.main.workbench().metrics();
            let is_busy =
                is_busy || charting.is_some_and(|one| one.stage() == &MetricsStage::Reading);
            let preview = self.main.workbench().preview_state();
            let is_busy = is_busy || preview.is_some_and(|one| one.stage == PreviewStage::Reading);
            let file = self.main.workbench().profile_file();
            let is_busy = is_busy || file.is_some_and(|one| one.stage == ProfileFileStage::Working);
            let recent = self.main.recent();
            let is_busy = is_busy || recent.is_busy() || recent.is_checking();
            quiet = if drawn == before && !is_busy {
                quiet + 1
            } else {
                0
            };
            if quiet == 5 {
                return output;
            }
            before = drawn;
            assert!(started.elapsed() < DEADLINE, "never settles: {before:?}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Sends events, then draws until nothing changes.
    pub fn act(&mut self, events: Vec<Event>) -> Vec<(u64, String)> {
        self.send(events);
        rows(&self.settle())
    }

    /// Everything drawn, as one text.
    pub fn text(&mut self) -> String {
        crate::support::all_text(&self.settle())
    }
}

/// The rows drawn: each line number with the text at the same height.
/// An unknown number is 0.
pub fn rows(output: &FullOutput) -> Vec<(u64, String)> {
    let texts = texts(output);
    let numbers = texts
        .iter()
        .filter(|(rect, text)| rect.min.x < 100.0 && (text == "?" || text.parse::<u64>().is_ok()));
    numbers
        .map(|(rect, number)| {
            let middle = rect.center().y;
            let text = texts.iter().find(|(other, text)| {
                other.min.x > rect.max.x
                    && (other.center().y - middle).abs() < 3.0
                    && text != "cut off"
            });
            (
                number.parse().unwrap_or(0),
                text.map(|(_, text)| text.clone()).unwrap_or_default(),
            )
        })
        .collect()
}

pub fn key(key: Key) -> Event {
    key_with(key, Modifiers::NONE)
}

pub fn key_with(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

pub fn wheel(notches: f32, modifiers: Modifiers) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos2(500.0, 300.0)),
        Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: Vec2::new(0.0, notches),
            phase: TouchPhase::Move,
            source: eframe::egui::MouseWheelSource::Unknown,
            modifiers,
        },
    ]
}

pub fn press(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// `count` lines, each with its number.
pub fn lines(count: usize) -> Vec<u8> {
    (1..=count)
        .flat_map(|line| format!("line {line}\n").into_bytes())
        .collect()
}
