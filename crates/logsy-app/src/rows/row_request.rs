use logsy_model::{ByteOffset, FileGeneration};

use crate::{Row, RowLimits};

/// The first row of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowTop {
    /// The first byte of its line.
    pub offset: ByteOffset,
    /// Its line number, if known.
    pub line: Option<u64>,
}

/// Where to move the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JumpTo {
    /// The first line.
    Start,
    /// The last line, at the bottom of the window.
    End,
    /// The line that holds this byte.
    Offset(ByteOffset),
    /// So many rows further down from a row, or up if negative.
    Rows {
        /// The row to count from.
        from: RowTop,
        /// How many rows.
        delta: i64,
    },
}

/// Which rows to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowTarget {
    /// The window at another place, with the rows around it.
    Jump(JumpTo),
    /// Rows from this one on.
    From(RowTop),
    /// Rows before this one.
    Before(RowTop),
}

/// What a [`RowView`](crate::RowView) needs next. Give it to
/// [`read_rows`](crate::read_rows) in a task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowRequest {
    /// The file generation it is about.
    pub generation: FileGeneration,
    /// Which rows.
    pub target: RowTarget,
    /// Rows in the window.
    pub window: usize,
    /// Rows to read on each side of it.
    pub overscan: usize,
    /// Bounds of what is read.
    pub limits: RowLimits,
}

/// Rows that a task read, in the order of the source and without a gap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowAnswer {
    /// What was asked.
    pub request: RowRequest,
    /// Where the window is now, for a [`RowTarget::Jump`].
    pub top: Option<RowTop>,
    /// The rows.
    pub rows: Vec<Row>,
    /// The length of the source when they were read.
    pub source_len: u64,
}
