//! Shared helpers: a temporary workspace and an investigation with every
//! kind of state.

use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use logsy_io::{
    ByteDigest, EncodingChoice, FileIdentity, FileSnapshot, PositionedReader, ReadLimits,
    ResetReason, SourceEncoding, SourceEvidence,
};
use logsy_model::{ByteOffset, ByteSpan, FileGeneration};
use logsy_parser::{Severity, SeverityFilter, TimeRange, UtcTimestamp};
use logsy_workspace::{
    SavedInvestigation, SavedPause, SavedPosition, SavedSelection, SavedSource, SavedSourceView,
    SavedTab, SavedTimelineView, Workspace,
};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-workspace-investigation-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }

    pub fn workspace(&self) -> PathBuf {
        self.0.join("incident.logsy")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A source with nothing chosen for it.
pub fn plain(path: &str) -> SavedSource {
    SavedSource {
        path: PathBuf::from(path),
        label: "app".to_owned(),
        encoding: EncodingChoice::Detect,
        profile: None,
        time_zone: None,
        reference_year: None,
        generation: FileGeneration::FIRST,
        evidence: None,
    }
}

/// Evidence of a real file in `folder`.
pub fn real_evidence(folder: &Folder) -> SourceEvidence {
    let path = folder.0.join("app.log");
    must(fs::write(&path, "one\ntwo\n"));
    let reader = must(PositionedReader::open(&path, ReadLimits::default()));
    must(SourceEvidence::of(&reader))
}

/// Evidence without an ID, with times before 1970 and far in the future.
pub fn odd_evidence() -> SourceEvidence {
    let span = must(ByteSpan::new(ByteOffset::new(5), ByteOffset::new(69)));
    SourceEvidence {
        identity: FileIdentity {
            id: None,
            snapshot: FileSnapshot {
                len: 1 << 40,
                modified: UNIX_EPOCH.checked_sub(Duration::new(11_644_473_600, 0)),
                created: UNIX_EPOCH.checked_add(Duration::new(40_000_000_000, 123_456_700)),
            },
        },
        tail: ByteDigest {
            span,
            value: u64::MAX - 3,
        },
    }
}

pub fn position(generation: u32, line: u64, offset: u64) -> SavedPosition {
    SavedPosition {
        generation: FileGeneration::from_raw(generation),
        line,
        offset: ByteOffset::new(offset),
    }
}

pub fn time(seconds: i64, nanos: u32) -> UtcTimestamp {
    must(UtcTimestamp::from_unix(seconds, nanos).ok_or("nanos"))
}

/// An investigation that uses every kind of state both ways.
pub fn full(folder: &Folder) -> SavedInvestigation {
    let sources = vec![
        SavedSource {
            label: "Zürich 東京 \"app\"".to_owned(),
            encoding: EncodingChoice::Override(SourceEncoding::Utf16Le),
            profile: Some("schema_version = 1\nname = \"mine\"\n".to_owned()),
            time_zone: Some("America/Toronto".to_owned()),
            reference_year: Some(2026),
            generation: FileGeneration::from_raw(7),
            evidence: Some(real_evidence(folder)),
            ..plain(r"C:\logs\it's\app.log")
        },
        SavedSource {
            profile: Some("schema_version = 1\nname = \"mine\"\n".to_owned()),
            evidence: Some(odd_evidence()),
            ..plain(r"\\server\share\app.log")
        },
        plain(r"\\?\C:\very\long.log"),
    ];
    let paused = SavedSourceView {
        paused: Some(SavedPause {
            anchor: Some(position(6, 12, 3_400)),
            stale: Some(ResetReason::Truncated),
            lines_before: 99,
        }),
        selection: Some(SavedSelection {
            generation: FileGeneration::from_raw(7),
            anchor: ByteOffset::new(500),
            active: ByteOffset::new(20),
        }),
    };
    let timeline = SavedTimelineView {
        sources: Some(vec![0, 2]),
        time: Some(must(TimeRange::new(time(-5, 1), time(900, 999_999_999)))),
        severity: Some(SeverityFilter::at_least(Severity::Warning).and_unknown()),
        text: Some("schema_version = 1\nname = \"t\"\n[[include]]\nliteral = \"x\"\n".to_owned()),
        at: Some(time(100, 7)),
    };
    SavedInvestigation {
        sources,
        tabs: vec![
            SavedTab::Source {
                source: 1,
                view: SavedSourceView::default(),
            },
            SavedTab::Timeline(timeline),
            SavedTab::Source {
                source: 0,
                view: paused,
            },
            SavedTab::Timeline(SavedTimelineView::default()),
            SavedTab::Source {
                source: 0,
                view: SavedSourceView {
                    paused: Some(SavedPause {
                        anchor: None,
                        stale: None,
                        lines_before: 0,
                    }),
                    selection: None,
                },
            },
        ],
        active_tab: Some(2),
        bookmarks: crate::bookmarks::every_kind(),
    }
}

pub fn saved(path: &Path, investigation: &SavedInvestigation) {
    let mut workspace = must(Workspace::create(path));
    must(workspace.save_investigation(investigation));
}

pub fn load(path: &Path) -> SavedInvestigation {
    must(must(Workspace::open(path)).investigation())
}
