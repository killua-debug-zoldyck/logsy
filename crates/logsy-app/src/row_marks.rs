use std::collections::BTreeMap;

use crate::{Row, RowSlot};

/// Most bytes of text that one frame looks through for marks, after its first
/// row. The rest waits for the next frame, so that a window full of very long
/// lines holds up nothing.
const BYTES_PER_FRAME: usize = 256 * 1024;

/// What to mark in the rows in view, found in their text: the matches of a
/// search, or the parts that highlight rules mark. So every mark in view is
/// drawn, also where a search has not been yet and beyond the results that
/// are kept.
///
/// It keeps only the rows of the last window, of one file generation.
#[derive(Debug)]
pub(crate) struct RowMarks<M> {
    /// By the first byte of the line.
    rows: BTreeMap<u64, RowMark<M>>,
}

#[derive(Debug)]
struct RowMark<M> {
    /// How much of the line was looked through; it can grow.
    text_len: usize,
    marks: Vec<M>,
}

impl<M> Default for RowMarks<M> {
    fn default() -> Self {
        Self {
            rows: BTreeMap::new(),
        }
    }
}

impl<M> RowMarks<M> {
    /// Looks through the rows of `window` that are new in it with `find`,
    /// and forgets the others. Returns whether some are left for the next
    /// frame.
    pub(crate) fn update(&mut self, window: &[RowSlot<'_>], find: impl Fn(&str) -> Vec<M>) -> bool {
        let mut old = std::mem::take(&mut self.rows);
        let mut looked_at = 0;
        let mut is_left = false;
        for slot in window {
            let RowSlot::Read { row, .. } = slot else {
                continue;
            };
            let start = row.start().get();
            let text = row.text();
            let known = old.remove(&start);
            if let Some(known) = known.filter(|known| known.text_len == text.len()) {
                self.rows.insert(start, known);
                continue;
            }
            if looked_at >= BYTES_PER_FRAME {
                is_left = true;
                continue;
            }
            looked_at += text.len();
            let mark = RowMark {
                text_len: text.len(),
                marks: find(text),
            };
            self.rows.insert(start, mark);
        }
        is_left
    }

    /// The marks in the text of `row`.
    pub(crate) fn of(&self, row: &Row) -> &[M] {
        self.rows
            .get(&row.start().get())
            .map_or(&[], |mark| &mark.marks)
    }
}
