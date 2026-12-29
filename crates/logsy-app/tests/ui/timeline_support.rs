//! A window with two logs of different formats and their timeline.

use std::time::{Duration, Instant};

use eframe::egui::{Event, FullOutput, Key, Modifiers, Pos2};
use logsy_app::{ReadingChoice, SourceStage, TimelineStage, WorkbenchConfig};
use logsy_io::PollConfig;
use logsy_model::SourceId;
use logsy_parser::BuiltinProfile;

use crate::log_window::{Window, key_with, press};
use crate::support::{all_text, must, texts};

/// `count` lines of the generic text format, at the even seconds.
pub fn text_log(count: u32) -> Vec<u8> {
    let line = |n: u32| {
        let level = ["INFO", "WARN", "ERROR", "DEBUG"][n as usize % 4];
        let at = 2 * n;
        format!(
            "2026-03-01 {:02}:{:02}:{:02}.000 {level} text {n}\n",
            9 + at / 3600,
            at / 60 % 60,
            at % 60
        )
    };
    (0..count).flat_map(|n| line(n).into_bytes()).collect()
}

/// `count` JSON lines in UTC, at the odd seconds.
pub fn json_log(count: u32) -> Vec<u8> {
    let line = |n: u32| {
        let at = 2 * n + 1;
        format!(
            "{{\"timestamp\":\"2026-03-01T{:02}:{:02}:{:02}.000Z\",\"level\":\"INFO\",\
             \"message\":\"json {n}\"}}\n",
            9 + at / 3600,
            at / 60 % 60,
            at % 60
        )
    };
    (0..count).flat_map(|n| line(n).into_bytes()).collect()
}

pub fn choice(profile: BuiltinProfile) -> ReadingChoice {
    let mut choice = ReadingChoice {
        time_zone: (profile != BuiltinProfile::JsonLines).then(|| "UTC".to_owned()),
        ..ReadingChoice::default()
    };
    choice.set_builtin(Some(profile));
    choice
}

/// A window that follows its files quickly.
pub fn quick() -> WorkbenchConfig {
    let (min, max) = (Duration::from_millis(10), Duration::from_millis(20));
    WorkbenchConfig {
        poll: must(PollConfig::new(min, max, 64)),
        ..WorkbenchConfig::default()
    }
}

/// [`quick`], with the Events chart counted in up to 240 buckets, the finer
/// ones that the tests of its keys, numbers and records were written for.
/// The window's own limit, fewer and wider bars, is tested with [`quick`].
pub fn fine() -> WorkbenchConfig {
    WorkbenchConfig {
        events_buckets: logsy_app::EventsBuckets(240),
        ..quick()
    }
}

pub fn open(window: &mut Window, name: &str, contents: &[u8]) -> SourceId {
    let path = window.log(name, contents);
    window.main.open(&[path]);
    window.settle();
    let session = window.main.workbench().session();
    let tab = session.active();
    match tab.and_then(|tab| session.tab(tab)?.source()) {
        Some(source) => {
            assert!(matches!(
                session.source(source).map(|one| one.stage()),
                Some(SourceStage::Open(_) | SourceStage::Failed { .. })
            ));
            source
        }
        None => panic!("{name} has no tab"),
    }
}

pub fn choose(window: &mut Window, source: SourceId, choice: ReadingChoice) {
    must(window.main.workbench_mut().set_reading(source, choice));
}

/// `a.log` (text) and `b.log` (JSON lines), each with its profile.
pub fn two_logs(config: WorkbenchConfig, count: u32) -> (Window, SourceId, SourceId) {
    let mut window = Window::with_config(config);
    let a = open(&mut window, "a.log", &text_log(count));
    let b = open(&mut window, "b.log", &json_log(count));
    choose(&mut window, a, choice(BuiltinProfile::GenericText));
    choose(&mut window, b, choice(BuiltinProfile::JsonLines));
    (window, a, b)
}

/// Ctrl + T, and waits for the timeline.
pub fn show_timeline(window: &mut Window) -> FullOutput {
    window.send(vec![key_with(Key::T, Modifiers::CTRL)]);
    built(window)
}

/// Waits until the timeline has ended and nothing changes.
pub fn built(window: &mut Window) -> FullOutput {
    let started = Instant::now();
    loop {
        let output = window.settle();
        let ended = window.main.workbench().timeline().is_some_and(|timeline| {
            !matches!(
                timeline.stage(),
                TimelineStage::Waiting | TimelineStage::Building
            )
        });
        if ended {
            return window.settle();
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "no timeline: {}",
            all_text(&output)
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The rows of the list: the texts from the left that are on one line with a
/// time, or with "no time".
pub fn timeline_rows(output: &FullOutput) -> Vec<String> {
    let drawn = texts(output);
    let is_time = |text: &str| {
        text == "no time" || (text.len() > 19 && text.as_bytes()[10] == b'T' && text.ends_with('Z'))
    };
    drawn
        .iter()
        .filter(|(_, text)| is_time(text))
        .map(|(rect, _)| {
            let middle = rect.center().y;
            let mut row: Vec<_> = drawn
                .iter()
                .filter(|(other, _)| (other.center().y - middle).abs() < 3.0)
                .collect();
            row.sort_by(|(a, _), (b, _)| a.min.x.total_cmp(&b.min.x));
            let row: Vec<&str> = row.iter().map(|(_, text)| text.as_str()).collect();
            row.join(" | ")
        })
        .collect()
}

/// Where `text` is drawn, the first time.
pub fn place(window: &mut Window, text: &str) -> Pos2 {
    let drawn = texts(&window.settle());
    match drawn.iter().find(|(_, one)| one == text) {
        Some((rect, _)) => rect.center(),
        None => panic!("{text:?} is not drawn: {drawn:?}"),
    }
}

/// Shows the timeline's filters of sources, levels and times, which wait
/// behind one line that says them.
pub fn show_filters(window: &mut Window) {
    click(window, "Change…");
}

/// A click where `text` is drawn.
pub fn click(window: &mut Window, text: &str) {
    let at = place(window, text);
    window.send(vec![Event::PointerMoved(at)]);
    window.send(vec![press(at, true)]);
    window.send(vec![press(at, false)]);
    window.settle();
}

pub fn says(window: &mut Window, expected: &str) {
    let text = window.text();
    assert!(text.contains(expected), "{expected:?} is not in {text}");
}
