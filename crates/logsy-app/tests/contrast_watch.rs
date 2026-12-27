//! Following Windows High Contrast: the setting is known before the
//! first frame, a change asks for one frame, and nothing else does.
//!
//! The setting is made up, so that no test changes the system's.

use std::io;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use logsy_app::{CONTRAST_CHECK_INTERVAL, ContrastWatch, UpdateSignal};
use logsy_platform::{ContrastColours, SystemColour};

/// A hit means that something never happens, not that the machine is slow.
const DEADLINE: Duration = Duration::from_secs(10);
/// Short, so that the tests do not wait for the real interval.
const EVERY: Duration = Duration::from_millis(2);

fn must<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{error:?}"),
    }
}

fn grey(level: u8) -> SystemColour {
    SystemColour {
        red: level,
        green: level,
        blue: level,
    }
}

fn theme() -> ContrastColours {
    ContrastColours {
        background: grey(0),
        text: grey(255),
        hyperlink: grey(200),
        inactive_text: grey(150),
        selected_background: grey(100),
        selected_text: grey(50),
    }
}

/// What the made-up setting answers next.
type Answer = Arc<Mutex<io::Result<Option<ContrastColours>>>>;

fn answer(answer: &Answer, now: io::Result<Option<ContrastColours>>) {
    *answer.lock().unwrap_or_else(PoisonError::into_inner) = now;
}

/// A watch of a made-up setting; it reports each read and each wake.
struct Watched {
    watch: ContrastWatch,
    answer: Answer,
    reads: Receiver<()>,
    wakes: Receiver<()>,
    signal: Arc<UpdateSignal>,
}

fn watched(first: io::Result<Option<ContrastColours>>) -> Watched {
    let answer: Answer = Arc::new(Mutex::new(first));
    let (read_sender, reads) = mpsc::channel();
    let (wake_sender, wakes) = mpsc::channel();
    let wake_sender = Mutex::new(wake_sender);
    let signal = Arc::new(UpdateSignal::new(move || {
        let sender = wake_sender.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = sender.send(());
    }));
    let shared = Arc::clone(&answer);
    let read = move || {
        let _ = read_sender.send(());
        let now = shared.lock().unwrap_or_else(PoisonError::into_inner);
        match &*now {
            Ok(colours) => Ok(*colours),
            Err(error) => Err(io::Error::new(error.kind(), error.to_string())),
        }
    };
    let watch = must(ContrastWatch::start(read, EVERY, Arc::clone(&signal)));
    Watched {
        watch,
        answer,
        reads,
        wakes,
        signal,
    }
}

impl Watched {
    /// Waits until the watch has read the setting `count` more times.
    fn wait_for_reads(&self, count: usize) {
        for _ in 0..count {
            must(self.reads.recv_timeout(DEADLINE));
        }
    }

    /// Waits for the watch to ask for a frame, and draws it as the UI does:
    /// the next change wakes it again.
    fn wait_for_frame(&self) {
        must(self.wakes.recv_timeout(DEADLINE));
        assert!(self.signal.take());
    }
}

#[test]
fn the_setting_is_known_before_the_first_frame() {
    let watched = watched(Ok(Some(theme())));
    assert_eq!(watched.watch.colours(), Some(theme()));
    let off = self::watched(Ok(None));
    assert_eq!(off.watch.colours(), None);
}

#[test]
fn a_change_asks_for_a_frame_and_is_then_known() {
    let watched = watched(Ok(None));
    answer(&watched.answer, Ok(Some(theme())));
    watched.wait_for_frame();
    assert_eq!(watched.watch.colours(), Some(theme()));
    answer(&watched.answer, Ok(None));
    watched.wait_for_frame();
    assert_eq!(watched.watch.colours(), None);
}

#[test]
fn an_unchanged_setting_asks_for_no_frame() {
    let watched = watched(Ok(Some(theme())));
    // The first read is the one before the first frame.
    watched.wait_for_reads(6);
    assert!(watched.wakes.try_recv().is_err());
}

#[test]
fn a_failed_read_keeps_the_colours_in_use() {
    let watched = watched(Ok(Some(theme())));
    answer(&watched.answer, Err(io::Error::other("no answer")));
    watched.wait_for_reads(6);
    assert_eq!(watched.watch.colours(), Some(theme()));
    assert!(watched.wakes.try_recv().is_err());
    // A later answer counts again.
    answer(&watched.answer, Ok(None));
    watched.wait_for_frame();
    assert_eq!(watched.watch.colours(), None);
}

#[test]
fn a_failed_first_read_means_the_designed_colours() {
    let watched = watched(Err(io::Error::other("no answer")));
    assert_eq!(watched.watch.colours(), None);
    answer(&watched.answer, Ok(Some(theme())));
    watched.wait_for_frame();
    assert_eq!(watched.watch.colours(), Some(theme()));
}

#[test]
fn dropping_the_watch_ends_its_thread() {
    let token = Arc::new(());
    let held = Arc::clone(&token);
    let signal = Arc::new(UpdateSignal::new(|| {}));
    let read = move || {
        let _held = &held;
        Ok(None)
    };
    // A long interval: dropping must not wait for it.
    let watch = must(ContrastWatch::start(read, DEADLINE, signal));
    // Dropped on another thread, so that a drop that never ends fails here.
    let (done, dropped) = mpsc::channel();
    thread::spawn(move || {
        drop(watch);
        let _ = done.send(());
    });
    must(dropped.recv_timeout(Duration::from_secs(2)));
    // The thread owned the reader; joined, it has dropped it.
    assert_eq!(Arc::strong_count(&token), 1);
}

#[test]
fn the_interval_is_short_and_not_zero() {
    assert!(CONTRAST_CHECK_INTERVAL > Duration::ZERO);
    assert!(CONTRAST_CHECK_INTERVAL <= Duration::from_secs(2));
}
