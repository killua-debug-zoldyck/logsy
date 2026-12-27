use logsy_io::ResolvedEncoding;
use logsy_model::{ByteOffset, FileGeneration};

use super::row_cache::RowCache;
use crate::{JumpTo, Row, RowAnswer, RowEnd, RowLimits, RowRequest, RowTarget, RowTop};

/// The window of one view on the rows of a source: where it is, what it shows
/// and what must be read next. It reads nothing itself.
///
/// In every frame: take [`window`](Self::window) to draw; if
/// [`next_request`](Self::next_request) gives one, run
/// [`read_rows`](crate::read_rows) in a task, in place of an earlier one that
/// still runs; hand its answers to [`accept`](Self::accept).
///
/// - **Moving** by a few rows happens at once, as far as rows are kept. For the
///   rest, and for jumps, the window stays where it is until the rows of the
///   new place are there, and then moves. So nothing on screen jumps when rows
///   arrive.
/// - **The position is in bytes,** not in lines: it is known without a line
///   index, means the same before and after one exists, and finding it costs
///   the same everywhere in the source.
#[derive(Debug)]
pub struct RowView {
    generation: FileGeneration,
    encoding: ResolvedEncoding,
    limits: RowLimits,
    cache: RowCache,
    top: RowTop,
    window: usize,
    source_len: u64,
    indexed_bytes: u64,
    /// Where the window goes once the rows there are read.
    moving_to: Option<JumpTo>,
    /// Where it went last. Until it moves again, later parts of the answer may
    /// still correct the place: the first one can come before the end of the
    /// source is known.
    arrived: Option<JumpTo>,
    /// The request that a task works on.
    asked: Option<RowRequest>,
    /// The length of the source when the window last went to its end, to stay
    /// there.
    followed_len: Option<u64>,
    /// Whether the last move was towards the end and has not been looked at.
    heading_for_end: bool,
    /// A request that failed. It is not asked again until something changes.
    failed: Option<RowRequest>,
}

/// A place in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowSlot<'a> {
    /// The row is there.
    Read {
        /// The row.
        row: &'a Row,
        /// Its line number, if known: the row's own, or counted from a row
        /// above it.
        line: Option<u64>,
    },
    /// The row exists and is being read.
    Waiting,
}

impl RowView {
    /// A view at the start of a source that is `source_len` bytes long.
    pub fn new(
        generation: FileGeneration,
        encoding: ResolvedEncoding,
        source_len: u64,
        limits: RowLimits,
    ) -> Self {
        Self {
            generation,
            encoding,
            limits,
            cache: RowCache::new(limits),
            top: RowTop {
                offset: encoding.content_start,
                line: Some(1),
            },
            window: 0,
            source_len,
            indexed_bytes: 0,
            moving_to: None,
            arrived: None,
            asked: None,
            followed_len: None,
            heading_for_end: false,
            failed: None,
        }
    }

    /// The source is on another generation: everything kept is dropped, and
    /// the window is at the start of the new one.
    pub fn reset(
        &mut self,
        generation: FileGeneration,
        encoding: ResolvedEncoding,
        source_len: u64,
    ) {
        let window = self.window;
        *self = Self::new(generation, encoding, source_len, self.limits);
        self.window = window;
    }

    /// The file generation it shows.
    pub fn generation(&self) -> FileGeneration {
        self.generation
    }

    /// How many rows fit into the window. Very tall windows are cut at a
    /// quarter of the rows that can be kept.
    /// A window that grows beyond the last line moves up, so that it stays
    /// full.
    pub fn resize(&mut self, rows: usize) {
        let rows = rows.min(self.limits.window_rows());
        let grows = rows > self.window;
        if rows != self.window {
            self.followed_len = None;
        }
        self.window = rows;
        let shown = self.window().len();
        if grows && shown > 0 && shown < rows && self.moving_to.is_none() && self.can_move_up() {
            let from = self.top;
            self.move_to(JumpTo::Rows { from, delta: 0 });
        }
    }

    /// The source is `source_len` bytes long now, of which `indexed_bytes`
    /// have their line numbers.
    pub fn source_grew(&mut self, source_len: u64, indexed_bytes: u64) {
        if (self.source_len, self.indexed_bytes) != (source_len, indexed_bytes) {
            self.source_len = source_len;
            self.indexed_bytes = indexed_bytes;
            self.failed = None;
        }
    }

    /// Moves down by `rows`, or up if negative. It stops at the first line,
    /// and at the last one at the bottom of the window.
    pub fn scroll_rows(&mut self, rows: i64) {
        self.heading_for_end = rows > 0;
        if let Some(JumpTo::Rows { from, delta }) = self.moving_to {
            let delta = delta.saturating_add(rows);
            self.move_to(JumpTo::Rows { from, delta });
            return;
        }
        // Any other move has not arrived yet, and the user scrolls what is
        // shown.
        self.moving_to = None;
        self.arrived = None;
        self.followed_len = None;
        let from = self.top;
        let mut at = from;
        let mut left = rows;
        while left != 0 {
            let next = if left > 0 {
                self.row_after(at)
            } else {
                self.row_before(at)
            };
            let Some(next) = next else {
                break;
            };
            at = next;
            left -= left.signum();
        }
        if left < 0 && at.offset <= self.encoding.content_start {
            left = 0;
        }
        if left == 0 && self.fills_window(at) {
            self.top = at;
            self.failed = None;
        } else if rows != 0 {
            self.move_to(JumpTo::Rows { from, delta: rows });
        }
    }

    /// Moves by whole windows, with one row of the old one still in view.
    pub fn scroll_pages(&mut self, pages: i64) {
        self.scroll_rows(pages.saturating_mul(self.page_rows()));
    }

    /// How many rows a page is: all that fit into the window but one.
    pub fn page_rows(&self) -> i64 {
        self.window.saturating_sub(1).max(1) as i64
    }

    /// Moves to the first line.
    pub fn to_start(&mut self) {
        self.move_to(JumpTo::Start);
        self.heading_for_end = false;
    }

    /// Moves so that the last line is at the bottom.
    pub fn to_end(&mut self) {
        self.move_to(JumpTo::End);
        self.heading_for_end = true;
    }

    /// Moves to the end if the source grew since the last call, or if the window
    /// moved. Call it in every frame while the view follows the newest line.
    pub fn follow_end(&mut self) {
        if self.followed_len != Some(self.source_len) {
            self.to_end();
            self.heading_for_end = false;
            self.followed_len = Some(self.source_len);
        }
    }

    /// Whether a move down has brought the last line into the window. Each move
    /// is told once, when it has arrived.
    pub fn take_reached_end(&mut self) -> bool {
        if !self.heading_for_end || self.moving_to.is_some() {
            return false;
        }
        self.heading_for_end = false;
        self.shows_end()
    }

    /// Whether the window holds the last line of the source, as far as the
    /// source's length is known: a wrapping view keeps that line in view.
    pub fn shows_end(&self) -> bool {
        match self.window().last() {
            None => true,
            Some(RowSlot::Waiting) => false,
            Some(RowSlot::Read { row, .. }) => match row.end() {
                RowEnd::NextLine(end) | RowEnd::EndOfSource(end) => end.get() >= self.source_len,
                RowEnd::Unknown => false,
            },
        }
    }

    /// As [`to_offset`](Self::to_offset) for a known line, which is at the top
    /// at once. If its rows cannot be read, the window stays there. A line
    /// before the text, which only a hand-edited investigation can name, is
    /// the start: every place in the window is at or after the text's start.
    pub(crate) fn jump_to_line(&mut self, top: RowTop) {
        if top.offset < self.encoding.content_start {
            self.to_start();
            return;
        }
        self.to_offset(top.offset);
        self.top = top;
    }

    /// Moves so that the line of byte `offset` is at the top, or as near as
    /// the end of the source allows.
    pub fn to_offset(&mut self, offset: ByteOffset) {
        self.move_to(JumpTo::Offset(offset));
        self.heading_for_end = false;
    }

    /// Moves to a fraction of the source's bytes, as a scroll bar does: 0 is
    /// the start and 1 the end.
    pub fn to_fraction(&mut self, fraction: f64) {
        let fraction = if fraction.is_nan() { 0.0 } else { fraction };
        if fraction <= 0.0 {
            self.to_start();
        } else if fraction >= 1.0 {
            self.to_end();
        } else {
            // A source has fewer bytes than a float counts exactly, 9 PB.
            let offset = fraction * self.scrollable_bytes() as f64;
            let start = self.encoding.content_start.get();
            self.to_offset(ByteOffset::new(start + offset as u64));
        }
    }

    /// Where the window is, as a fraction that [`to_fraction`](Self::to_fraction)
    /// takes.
    pub fn fraction(&self) -> f64 {
        let scrollable = self.scrollable_bytes();
        if scrollable == 0 {
            return 0.0;
        }
        let above = self.top.offset.get() - self.encoding.content_start.get();
        (above as f64 / scrollable as f64).min(1.0)
    }

    /// How much of the source's bytes the window shows, for the length of a
    /// scroll bar's handle.
    pub fn shown_fraction(&self) -> f64 {
        let start = self.encoding.content_start.get();
        let bytes = self.source_len.saturating_sub(start);
        if bytes == 0 {
            return 1.0;
        }
        1.0 - self.scrollable_bytes() as f64 / bytes as f64
    }

    /// The first row of the window.
    pub fn top(&self) -> RowTop {
        self.top
    }

    /// The rows of the window, from the top. Fewer than the window has room
    /// for only if the source ends before.
    pub fn window(&self) -> Vec<RowSlot<'_>> {
        let mut slots = Vec::with_capacity(self.window);
        let mut at = Some(self.top.offset.get());
        let mut line = self.top.line;
        while slots.len() < self.window {
            let Some(start) = at.filter(|start| *start < self.source_len) else {
                break;
            };
            let Some(row) = self.cache.get(start) else {
                // What follows exists if its lines do, which nobody knows:
                // the rest of the window waits.
                slots.resize(self.window, RowSlot::Waiting);
                break;
            };
            line = line.or(row.line());
            slots.push(RowSlot::Read { row, line });
            line = line.map(|line| line + 1);
            at = match row.end() {
                RowEnd::NextLine(next) => Some(next.get()),
                RowEnd::EndOfSource(_) => None,
                RowEnd::Unknown => {
                    slots.resize(self.window, RowSlot::Waiting);
                    break;
                }
            };
        }
        slots
    }

    /// The first byte of the text, after any byte order mark.
    pub fn content_start(&self) -> ByteOffset {
        self.encoding.content_start
    }

    /// The end of the source, as far as it is known.
    pub fn source_end(&self) -> ByteOffset {
        ByteOffset::new(self.source_len).max(self.encoding.content_start)
    }

    /// The row whose line holds byte `offset`, if it is kept. The end of a
    /// source belongs to the last line only if that has no terminator.
    pub fn row_with(&self, offset: ByteOffset) -> Option<&Row> {
        self.cache.with(offset.get())
    }

    /// The row whose line ends where `start` is, if it is kept.
    pub fn row_before_offset(&self, start: ByteOffset) -> Option<&Row> {
        self.cache.before(start.get())
    }

    /// Scrolls as little as needed to have the line of byte `offset` in the
    /// window, or goes there if it is not kept. It is no move towards the end
    /// ([`take_reached_end`](Self::take_reached_end)).
    pub fn bring_into_view(&mut self, offset: ByteOffset) {
        let start = match (self.row_with(offset), self.row_before_offset(offset)) {
            (Some(row), _) => Some(row.start()),
            // A line starts where a kept row ends, except at the end of the
            // source: there the end belongs to the last line.
            (None, Some(row)) if offset == self.source_end() => Some(row.start()),
            (None, Some(_)) => Some(offset),
            (None, None) => None,
        };
        match start.and_then(|start| self.rows_to(start)) {
            Some(0) => {}
            Some(rows) => self.scroll_rows(rows),
            None if offset == self.source_end() => self.to_end(),
            None => self.to_offset(offset),
        }
        self.heading_for_end = false;
    }

    /// How far to scroll until the row at `start` is in the window, if every
    /// row up to it is kept.
    fn rows_to(&self, start: ByteOffset) -> Option<i64> {
        let mut at = self.top;
        let mut away = 0;
        if start < at.offset {
            while at.offset > start {
                at = self.row_before(at)?;
                away -= 1;
            }
            return Some(away);
        }
        while at.offset < start {
            at = self.row_after(at)?;
            away += 1;
        }
        Some((away + 1 - self.window as i64).max(0))
    }

    /// The row that starts at `start`, if it is kept.
    pub fn row(&self, start: ByteOffset) -> Option<&Row> {
        self.cache.get(start.get())
    }

    /// What to read now, if anything. Each request is given out once; it
    /// replaces the one before.
    pub fn next_request(&mut self) -> Option<RowRequest> {
        let request = RowRequest {
            generation: self.generation,
            target: self.target()?,
            window: self.window,
            overscan: self.window,
            limits: self.limits,
        };
        if self.asked == Some(request) || self.failed == Some(request) {
            return None;
        }
        self.asked = Some(request);
        Some(request)
    }

    /// Takes over rows that a task read. An answer about another generation
    /// is dropped, and a late one never moves the window. Returns whether
    /// anything was taken over.
    pub fn accept(&mut self, answer: RowAnswer) -> bool {
        if answer.request.generation != self.generation {
            return false;
        }
        self.source_len = self.source_len.max(answer.source_len);
        if let (Some(top), RowTarget::Jump(to)) = (answer.top, answer.request.target)
            && (self.moving_to == Some(to)
                || (self.moving_to.is_none() && self.arrived == Some(to)))
        {
            self.top = top;
            self.moving_to = None;
            self.arrived = Some(to);
        }
        self.cache.insert(answer.rows, self.top.offset.get());
        let row = self.cache.get(self.top.offset.get());
        self.top.line = row.and_then(Row::line).or(self.top.line);
        true
    }

    /// Whether a task still reads what was asked for last. Until it ends, the
    /// window can still move to where it was sent.
    pub fn is_waiting(&self) -> bool {
        self.asked.is_some()
    }

    /// The task for `request` ended, with or without its answer. `failed`
    /// keeps it from being asked again until the source changes or the window
    /// moves.
    pub fn finished(&mut self, request: &RowRequest, failed: bool) {
        if self.asked.as_ref() != Some(request) {
            return;
        }
        self.asked = None;
        if failed {
            self.moving_to = None;
        }
        // The same again would end the same way.
        if failed || self.target() == Some(request.target) {
            self.failed = Some(*request);
        }
    }

    /// The task for `request` could not be started: it is asked for again.
    pub fn not_started(&mut self, request: &RowRequest) {
        if self.asked.as_ref() == Some(request) {
            self.asked = None;
        }
    }

    /// The task that works on the last request was lost. It is not asked for
    /// again until something changes.
    pub fn lost(&mut self) {
        if let Some(request) = self.asked {
            self.finished(&request, true);
        }
    }

    /// Forgets every kept row, as for a tab that is not shown. The place
    /// stays.
    pub fn release(&mut self) {
        self.cache.clear();
        self.asked = None;
    }

    /// How many rows are kept, and in how much memory.
    pub fn kept(&self) -> (usize, usize) {
        (self.cache.len(), self.cache.cost())
    }

    fn move_to(&mut self, to: JumpTo) {
        self.followed_len = None;
        self.moving_to = Some(to);
        self.arrived = None;
        self.failed = None;
    }

    /// What is missing: first the place the window moves to, then rows in the
    /// window, then rows around it.
    fn target(&self) -> Option<RowTarget> {
        if self.window == 0 {
            return None;
        }
        if let Some(to) = self.moving_to {
            return Some(RowTarget::Jump(to));
        }
        // Half a window in reserve on each side is enough to ask for more.
        let reserve = self.window / 2;
        let mut at = self.top;
        for _ in 0..self.window + reserve {
            if at.offset.get() >= self.source_len {
                break;
            }
            let Some(row) = self.cache.get(at.offset.get()) else {
                return Some(RowTarget::From(at));
            };
            if self.is_outdated(row) {
                return Some(RowTarget::From(at));
            }
            match self.row_after(at) {
                Some(next) => at = next,
                None => break,
            }
        }
        let mut at = self.top;
        for _ in 0..reserve {
            if at.offset <= self.encoding.content_start {
                break;
            }
            match self.row_before(at) {
                Some(before) => at = before,
                None => return Some(RowTarget::Before(at)),
            }
        }
        // Rows that were read before the index came by: read once more, now
        // that their numbers can be found.
        let needs_number = self.top.line.is_none() && self.top.offset.get() < self.indexed_bytes;
        needs_number.then_some(RowTarget::Jump(JumpTo::Offset(self.top.offset)))
    }

    fn can_move_up(&self) -> bool {
        self.top.offset > self.encoding.content_start
    }

    /// Whether the line may have grown since the row was read.
    fn is_outdated(&self, row: &Row) -> bool {
        matches!(row.end(), RowEnd::EndOfSource(end) if end.get() < self.source_len)
    }

    fn row_after(&self, at: RowTop) -> Option<RowTop> {
        let next = self.cache.get(at.offset.get())?.next()?;
        let line = at.line.map(|line| line + 1);
        (next < self.source_len).then(|| RowTop {
            offset: ByteOffset::new(next),
            line: line.or(self.cache.get(next).and_then(Row::line)),
        })
    }

    fn row_before(&self, at: RowTop) -> Option<RowTop> {
        let row = self.cache.before(at.offset.get())?;
        Some(RowTop {
            offset: row.start(),
            line: at.line.map(|line| line.saturating_sub(1)).or(row.line()),
        })
    }

    /// Whether the window can be at `at` without showing anything below the
    /// last line, as far as the kept rows tell.
    fn fills_window(&self, at: RowTop) -> bool {
        if at.offset <= self.encoding.content_start {
            return true;
        }
        let mut at = at;
        for _ in 1..self.window {
            let Some(next) = self.row_after(at) else {
                return false;
            };
            at = next;
        }
        self.cache.get(at.offset.get()).is_some()
    }

    /// Bytes of text above the last window, as far as that is known.
    fn scrollable_bytes(&self) -> u64 {
        let in_window: u64 = self
            .window()
            .iter()
            .filter_map(|slot| match slot {
                RowSlot::Read { row, .. } => match row.end() {
                    RowEnd::NextLine(end) | RowEnd::EndOfSource(end) => {
                        Some(end.get() - row.start().get())
                    }
                    RowEnd::Unknown => None,
                },
                RowSlot::Waiting => None,
            })
            .sum();
        self.source_len
            .saturating_sub(self.encoding.content_start.get())
            .saturating_sub(in_window)
    }
}
