//! Opens the real Logsy window, acts on it from a script and takes pictures
//! of it, for checks by hand on a developer machine. It needs a display, so
//! neither `cargo test` nor CI runs it.
//!
//! ```text
//! cargo run --release -p logsy-app --example drive_window -- [--no-vsync] <script> [logsy arguments]
//! ```
//!
//! Each line of the script is a time in milliseconds after the first frame,
//! then an action:
//!
//! ```text
//! 500  picture C:\scratch\window.bmp
//! 1000 mark before the updates
//! 1000 updates 5000
//! 6000 mark after the updates
//! 7000 close
//! ```
//!
//! Input reaches this window only, and is made up: the real mouse and keyboard
//! are not touched.
//!
//! ```text
//! 500  key PageDown            (also: key F ctrl, key Home shift)
//! 600  text app.log
//! 700  wheel -3                (also: wheel 1 ctrl)
//! 800  move 400 300            (then: press, release)
//! 900  scroll 10000            (a notch in every frame, down and up in turn)
//! ```
//!
//! `scroll` ends with the times between frames. `size 480 320` makes the
//! window that big inside. `scale 1.5` draws everything 1.5 times as large,
//! as egui's zoom does, without changing Windows' display settings. `contrast`
//! shows the window as with the classic
//! High Contrast Black theme on, `contrast white` as with High Contrast
//! White, without changing Windows' settings.
//!
//! `watch 10000` records the times between the frames that come for 10 s,
//! asking for none itself. `latency 50` sends Page Down and Page Up in turn,
//! 50 keys, and prints the time from egui getting each key to the end of
//! drawing its frame. The first frame prints how long after the start of
//! the program it came.
//!
//! `mark` prints how many frames were drawn since the last mark. `updates`
//! reports changes as fast as one thread can, for so many milliseconds.
//!
//! Pictures come from egui, so they show this window and nothing else of the
//! screen. The window closes after four minutes even without `close`.
//!
//! `--no-vsync` opens the window without waiting for the display when it
//! presents a frame, so that only Logsy's own pacing caps the frames.

use std::collections::VecDeque;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use eframe::egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, RawInput,
    TouchPhase, Ui, ViewportCommand, pos2, vec2,
};
use eframe::glow;
use logsy_app::ui::{LogsyWindow, WindowOptions, run_with};
use logsy_app::{CONTRAST_CHECK_INTERVAL, ContrastWatch};
use logsy_platform::ContrastColours;

mod frame_times;
mod picture;
mod themes;

use frame_times::{KeyLatency, Recording};
use picture::write_bmp;
use themes::{high_contrast_black, high_contrast_white};

/// The window never stays open longer: long enough for a few phases of a
/// minute each.
const TIME_LIMIT: Duration = Duration::from_secs(240);

enum Action {
    Picture(PathBuf),
    Mark(String),
    Updates(Duration),
    Input(Vec<Event>),
    Press(bool),
    Scroll(Duration),
    Watch(Duration),
    Latency(u32),
    Size(f32, f32),
    Scale(f32),
    Contrast(ContrastColours),
    Close,
}

struct Driver {
    window: LogsyWindow,
    script: VecDeque<(Duration, Action)>,
    started: Option<Instant>,
    frames: u64,
    marked: Instant,
    updating: Vec<JoinHandle<u64>>,
    pointer: Pos2,
    /// `scroll`, which asks for every frame.
    scrolling: Option<Recording>,
    /// `watch`, which asks for none.
    watching: Option<Recording>,
    latency: Option<KeyLatency>,
    /// When `main` began, for the time to the first frame.
    launched: Instant,
}

impl eframe::App for Driver {
    fn raw_input_hook(&mut self, ctx: &eframe::egui::Context, input: &mut RawInput) {
        if self.started.is_none() {
            let after = self.launched.elapsed().as_secs_f64() * 1e3;
            println!("first frame {after:.1} ms after start");
        }
        let started = *self.started.get_or_insert_with(Instant::now);
        // Windows need not have given this window the keyboard, and then no
        // control would take the made-up keys.
        input.focused = true;
        while let Some((at, _)) = self.script.front() {
            if *at > started.elapsed() {
                break;
            }
            match self.script.pop_front() {
                Some((_, Action::Picture(path))) => {
                    ctx.request_screenshot(move |image| match write_bmp(&path, &image) {
                        Ok(()) => println!("wrote {}", path.display()),
                        Err(error) => eprintln!("{}: {error}", path.display()),
                    });
                    ctx.request_repaint();
                }
                Some((_, Action::Mark(label))) => {
                    let (frames, time) = (self.frames, self.marked.elapsed());
                    println!("{label}: {frames} frames in {time:?}");
                    self.frames = 0;
                    self.marked = Instant::now();
                }
                Some((_, Action::Updates(time))) => {
                    let signal = self.window.update_signal();
                    self.updating.push(thread::spawn(move || {
                        let (started, mut updates) = (Instant::now(), 0);
                        while started.elapsed() < time {
                            signal.updated();
                            updates += 1;
                        }
                        updates
                    }));
                }
                Some((_, Action::Input(events))) => {
                    for event in &events {
                        if let Event::PointerMoved(pos) = event {
                            self.pointer = *pos;
                        }
                    }
                    input.events.extend(events);
                }
                Some((_, Action::Press(pressed))) => input.events.push(Event::PointerButton {
                    pos: self.pointer,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }),
                Some((_, Action::Scroll(time))) => {
                    self.scrolling = Some(Recording::new("between frames", time));
                }
                Some((_, Action::Watch(time))) => {
                    self.watching = Some(Recording::new("watched frames", time));
                }
                Some((_, Action::Latency(keys))) => {
                    self.latency = Some(KeyLatency::new(keys));
                    ctx.request_repaint();
                }
                Some((_, Action::Size(width, height))) => {
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(width, height)));
                }
                Some((_, Action::Scale(factor))) => ctx.set_zoom_factor(factor),
                Some((_, Action::Contrast(theme))) => {
                    let read = move || Ok(Some(theme));
                    let signal = self.window.update_signal();
                    match ContrastWatch::start(read, CONTRAST_CHECK_INTERVAL, signal) {
                        Ok(watch) => self.window.watch_contrast(watch),
                        Err(error) => eprintln!("contrast: {error}"),
                    }
                    ctx.request_repaint();
                }
                Some((_, Action::Close)) => ctx.send_viewport_cmd(ViewportCommand::Close),
                None => break,
            }
        }
        let now = Instant::now();
        if self
            .watching
            .as_mut()
            .is_some_and(|watching| watching.frame(now))
        {
            self.watching = None;
        }
        if let Some(latency) = &mut self.latency {
            latency.press(now, &mut input.events);
        }
        if let Some(scrolling) = &mut self.scrolling {
            if scrolling.frame(now) {
                self.scrolling = None;
            } else {
                let down = scrolling.between.len() / 400 % 2 == 0;
                input.events.push(Event::PointerMoved(pos2(400.0, 300.0)));
                input
                    .events
                    .push(wheel(if down { -1.0 } else { 1.0 }, Modifiers::NONE));
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.frames += 1;
        self.window.ui(ui, frame);
        if self.scrolling.is_some() {
            ui.ctx().request_repaint();
        }
        if let Some(latency) = &mut self.latency {
            match latency.drawn(Instant::now()) {
                Some(wait) => ui.ctx().request_repaint_after(wait),
                None => self.latency = None,
            }
        }
        // Here and not in the hook: egui forgets a request for a frame when
        // the next one begins.
        if let (Some(started), Some((at, _))) = (self.started, self.script.front()) {
            ui.ctx()
                .request_repaint_after(at.saturating_sub(started.elapsed()));
        }
    }

    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        let closing = Instant::now();
        self.window.on_exit(gl);
        println!("shut down in {:?}", closing.elapsed());
        for thread in self.updating.drain(..) {
            match thread.join() {
                Ok(updates) => println!("{updates} updates reported"),
                Err(_) => eprintln!("the updating thread panicked"),
            }
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let launched = Instant::now();
    let mut arguments = std::env::args_os().skip(1).peekable();
    let vsync = arguments.next_if(|first| first == "--no-vsync").is_none();
    let script = arguments
        .next()
        .ok_or("usage: drive_window [--no-vsync] <script> ...")?;
    let mut script = read_script(Path::new(&script))?;
    script.push_back((TIME_LIMIT, Action::Close));
    run_with(arguments, &WindowOptions { vsync }, |window| {
        Box::new(Driver {
            window,
            script,
            started: None,
            frames: 0,
            marked: Instant::now(),
            updating: Vec::new(),
            pointer: Pos2::ZERO,
            scrolling: None,
            watching: None,
            latency: None,
            launched,
        })
    })?;
    Ok(())
}

fn read_script(path: &Path) -> Result<VecDeque<(Duration, Action)>, Box<dyn Error>> {
    let mut script = VecDeque::new();
    for line in fs::read_to_string(path)?.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (time, action) = line.split_once(char::is_whitespace).ok_or("no action")?;
        let action = match action.trim().split_once(' ') {
            None if action.trim() == "close" => Action::Close,
            None if action.trim() == "contrast" => Action::Contrast(high_contrast_black()),
            Some(("contrast", "white")) => Action::Contrast(high_contrast_white()),
            Some(("scale", factor)) => Action::Scale(factor.parse()?),
            Some(("picture", path)) => Action::Picture(PathBuf::from(path)),
            Some(("mark", label)) => Action::Mark(label.to_owned()),
            Some(("updates", millis)) => Action::Updates(Duration::from_millis(millis.parse()?)),
            Some(("text", text)) => Action::Input(vec![Event::Text(text.to_owned())]),
            Some(("scroll", millis)) => Action::Scroll(Duration::from_millis(millis.parse()?)),
            Some(("watch", millis)) => Action::Watch(Duration::from_millis(millis.parse()?)),
            Some(("latency", keys)) => Action::Latency(keys.parse()?),
            Some(("size", size)) => {
                let (width, height) = size.split_once(' ').ok_or("size needs two numbers")?;
                Action::Size(width.parse()?, height.parse()?)
            }
            Some((name @ ("key" | "wheel" | "move"), rest)) => Action::Input(input(name, rest)?),
            None if action.trim() == "press" => Action::Press(true),
            None if action.trim() == "release" => Action::Press(false),
            _ => return Err(format!("unknown action {action:?}").into()),
        };
        script.push_back((Duration::from_millis(time.parse()?), action));
    }
    Ok(script)
}

fn input(name: &str, rest: &str) -> Result<Vec<Event>, Box<dyn Error>> {
    let words: Vec<&str> = rest.split_whitespace().collect();
    let first = *words
        .first()
        .ok_or("something is missing after the action")?;
    let modifiers = Modifiers {
        ctrl: words.contains(&"ctrl"),
        command: words.contains(&"ctrl"),
        shift: words.contains(&"shift"),
        ..Modifiers::NONE
    };
    Ok(match name {
        "wheel" => vec![wheel(first.parse()?, modifiers)],
        "move" => {
            let y = words.get(1).ok_or("move needs two numbers")?;
            vec![Event::PointerMoved(pos2(first.parse()?, y.parse()?))]
        }
        _ => {
            let key = Key::from_name(first).ok_or_else(|| format!("unknown key {first}"))?;
            let event = |pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            vec![event(true), event(false)]
        }
    })
}

fn wheel(notches: f32, modifiers: Modifiers) -> Event {
    Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, notches),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers,
    }
}
