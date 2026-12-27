//! Shared helpers: a live source fed with events, as a monitor would.

use std::fmt::Display;

use logsy_app::{Bookmarks, LinePosition, LiveSource};
use logsy_index::CheckpointInterval;
use logsy_io::{EncodingChoice, FollowEvent, ResetReason, resolve_encoding};
use logsy_model::{ByteOffset, ByteSpan, FileGeneration, SourceId};

pub const SOURCE: SourceId = SourceId::from_raw(4);

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

pub struct Live {
    pub source: LiveSource,
    pub bookmarks: Bookmarks,
}

impl Live {
    pub fn new() -> Self {
        let encoding = resolve_encoding(EncodingChoice::Detect, b"");
        let first = FileGeneration::FIRST;
        let mut bookmarks = Bookmarks::default();
        must(bookmarks.open_source(SOURCE, first));
        Self {
            source: LiveSource::new(SOURCE, first, CheckpointInterval::default(), encoding),
            bookmarks,
        }
    }

    pub fn with(text: &str) -> Self {
        let mut live = Self::new();
        live.append(text);
        live
    }

    pub fn event(&mut self, event: &FollowEvent<'_>) {
        must(self.source.apply(event, &mut self.bookmarks));
    }

    pub fn append(&mut self, text: &str) {
        let generation = self.source.view().generation();
        let start = must(self.source.index().index(generation)).indexed_bytes();
        let end = start + text.len() as u64;
        let span = must(ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)));
        self.event(&FollowEvent::Appended {
            generation,
            span,
            bytes: text.as_bytes(),
            held_back: 0,
        });
    }

    /// The next generation, as rotation, truncation or replacement start one.
    pub fn reset(&mut self, reason: ResetReason) {
        let generation = must(self.source.view().generation().checked_next());
        self.event(&FollowEvent::Reset {
            generation,
            reason,
            encoding: resolve_encoding(EncodingChoice::Detect, b""),
        });
    }

    pub fn pause(&mut self, position: LinePosition) {
        must(self.source.view_mut().pause_at(Some(position)));
    }

    /// The newest line's number and offset, and whether it is partial.
    pub fn latest(&self) -> Option<(u64, u64, bool)> {
        let latest = self.source.view().latest()?;
        let position = latest.position;
        Some((position.line, position.offset.get(), latest.partial))
    }
}

/// A line of generation `raw`.
pub fn at(raw: u32, line: u64, offset: u64) -> LinePosition {
    LinePosition {
        source: SOURCE,
        generation: FileGeneration::from_raw(raw),
        line,
        offset: ByteOffset::new(offset),
    }
}
