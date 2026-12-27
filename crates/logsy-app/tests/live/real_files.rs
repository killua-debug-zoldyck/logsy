//! The whole path from a file on disk: monitor, live source, bookmarks.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use logsy_app::{Bookmarks, LiveSource};
use logsy_index::CheckpointInterval;
use logsy_io::{
    EncodingChoice, FollowedSource, PollConfig, ReadLimits, ResetReason, SourceMonitor,
};

use crate::support::{SOURCE, at, must};

struct Followed {
    folder: PathBuf,
    path: PathBuf,
    monitor: SourceMonitor,
    live: LiveSource,
    bookmarks: Bookmarks,
    now: Instant,
}

impl Drop for Followed {
    fn drop(&mut self) {
        self.monitor.remove(SOURCE);
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl Followed {
    fn new(text: impl AsRef<[u8]>) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "logsy-app-live-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&folder));
        let path = folder.join("app.log");
        must(fs::write(&path, text));
        let followed = must(FollowedSource::open(
            &path,
            EncodingChoice::Detect,
            ReadLimits::default(),
        ));
        let now = Instant::now();
        let mut bookmarks = Bookmarks::default();
        must(bookmarks.open_source(SOURCE, followed.generation()));
        let live = LiveSource::new(
            SOURCE,
            followed.generation(),
            CheckpointInterval::default(),
            followed.encoding(),
        );
        let mut monitor = SourceMonitor::new(PollConfig::default());
        monitor.add(SOURCE, followed, now);
        let mut opened = Self {
            folder,
            path,
            monitor,
            live,
            bookmarks,
            now,
        };
        opened.tick();
        opened
    }

    /// One monitor tick, late enough that the source is due.
    fn tick(&mut self) {
        self.now += Duration::from_secs(60);
        let (live, bookmarks) = (&mut self.live, &mut self.bookmarks);
        let reports = self.monitor.tick(self.now, |_, event| {
            must(live.apply(&event, bookmarks));
        });
        for report in &reports {
            self.live.view_mut().record(report);
        }
    }

    fn append(&mut self, text: &str) {
        let mut file = must(OpenOptions::new().append(true).open(&self.path));
        must(file.write_all(text.as_bytes()));
        drop(file);
        self.tick();
    }
}

#[test]
fn positions_count_the_byte_order_mark_that_the_follower_skips() {
    let utf16: Vec<u8> = "\u{feff}one\ntwo\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    for (contents, second_line) in [("\u{feff}one\ntwo\n".as_bytes(), 7), (&utf16, 10)] {
        let log = Followed::new(contents);
        let latest = log.live.view().latest().map(|line| line.position);
        assert_eq!(latest, Some(at(0, 2, second_line)));
        let index = must(log.live.index().index(log.live.index().generation()));
        assert_eq!(index.indexed_bytes(), contents.len() as u64);
        assert_eq!(index.line_count(), 2);

        let mut log = log;
        must(fs::rename(&log.path, log.folder.join("app.log.1")));
        must(fs::write(&log.path, contents));
        log.tick();
        let latest = log.live.view().latest().map(|line| line.position);
        assert_eq!(latest, Some(at(1, 2, second_line)), "also after a reset");
    }
}

#[test]
fn the_anchor_survives_appends_and_resume_reaches_the_newest_line() {
    let mut log = Followed::new("one\ntwo\n");
    must(log.live.view_mut().pause_at(Some(at(0, 1, 0))));
    log.append("three\n");
    log.append("four\nfi");
    let view = log.live.view();
    assert_eq!(view.new_lines(), 3);
    assert_eq!(
        view.anchor().map(|anchor| anchor.position),
        Some(at(0, 1, 0))
    );
    let latest = log.live.view_mut().resume();
    let latest = latest.map(|line| (line.position, line.partial));
    assert_eq!(latest, Some((at(0, 5, 19), true)));
}

#[test]
fn rotation_and_truncation_while_paused_make_the_anchor_and_bookmarks_stale() {
    for reason in [ResetReason::Replaced, ResetReason::Truncated] {
        let mut log = Followed::new("one\ntwo\nthree\n");
        must(log.live.view_mut().pause_at(Some(at(0, 2, 4))));
        must(log.bookmarks.toggle(at(0, 3, 8)));
        if reason == ResetReason::Replaced {
            must(fs::rename(&log.path, log.folder.join("app.log.1")));
        }
        must(fs::write(&log.path, "new\n"));
        log.tick();

        let anchor = log.live.view().anchor();
        assert_eq!(
            anchor.map(|anchor| (anchor.position, anchor.stale)),
            Some((at(0, 2, 4), Some(reason)))
        );
        assert!(log.bookmarks.iter().all(|bookmark| bookmark.stale));
        let latest = log.live.view_mut().resume();
        assert_eq!(latest.map(|line| line.position), Some(at(1, 1, 0)));
    }
}
