use std::error::Error;
use std::fmt;

use logsy_parser::LevelSearchLimit;

/// Default most source bytes of one line that are shown, 16 KiB. The rest of
/// a longer line is cut off, and the row says so. **Provisional**: the product
/// owner must confirm it.
pub const DEFAULT_ROW_TEXT_BYTES: usize = 16 * 1024;
/// Most source bytes of a line that can be configured, 1 MiB.
pub const MAX_ROW_TEXT_BYTES: usize = 1024 * 1024;

/// Default most memory for the rows that one view keeps, 8 MiB.
/// **Provisional**: the maintainer must confirm it.
pub const DEFAULT_ROW_CACHE_BYTES: usize = 8 * 1024 * 1024;
/// Most memory for rows that can be configured, 256 MiB.
pub const MAX_ROW_CACHE_BYTES: usize = 256 * 1024 * 1024;
/// Least memory for rows, 64 KiB: a window of short lines.
const MIN_ROW_CACHE_BYTES: usize = 64 * 1024;

/// Default most rows that one view keeps: a window of 100 rows, several times.
/// **Provisional**: the maintainer must confirm it.
pub const DEFAULT_ROW_CACHE_ROWS: usize = 2_000;
/// Most rows that can be configured.
pub const MAX_ROW_CACHE_ROWS: usize = 100_000;
/// Fewest rows: a tall window with what is read around it.
const MIN_ROW_CACHE_ROWS: usize = 500;

/// Validated bounds of the rows that one view keeps, and of the work for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowLimits {
    text_bytes: usize,
    cache_bytes: usize,
    cache_rows: usize,
    level_search: LevelSearchLimit,
}

impl RowLimits {
    /// Shows at most `text_bytes` of a line, and keeps at most `cache_rows`
    /// rows in at most `cache_bytes` of memory.
    ///
    /// # Errors
    ///
    /// Returns [`RowLimitsError`], naming the first value outside its range.
    pub fn new(
        text_bytes: usize,
        cache_bytes: usize,
        cache_rows: usize,
    ) -> Result<Self, RowLimitsError> {
        let check = |name, value, min, max| {
            if (min..=max).contains(&value) {
                Ok(value)
            } else {
                Err(RowLimitsError {
                    name,
                    value,
                    min,
                    max,
                })
            }
        };
        Ok(Self {
            text_bytes: check("bytes of a line", text_bytes, 1, MAX_ROW_TEXT_BYTES)?,
            cache_bytes: check(
                "bytes of kept rows",
                cache_bytes,
                MIN_ROW_CACHE_BYTES,
                MAX_ROW_CACHE_BYTES,
            )?,
            cache_rows: check(
                "kept rows",
                cache_rows,
                MIN_ROW_CACHE_ROWS,
                MAX_ROW_CACHE_ROWS,
            )?,
            level_search: LevelSearchLimit::default(),
        })
    }

    /// The same limits, with another one for how far from the start of a line
    /// its level is looked for.
    pub fn with_level_search(self, level_search: LevelSearchLimit) -> Self {
        Self {
            level_search,
            ..self
        }
    }

    /// Most source bytes of one line that are shown.
    pub fn text_bytes(self) -> usize {
        self.text_bytes
    }

    /// Most memory for the kept rows.
    pub fn cache_bytes(self) -> usize {
        self.cache_bytes
    }

    /// Most kept rows.
    pub fn cache_rows(self) -> usize {
        self.cache_rows
    }

    /// How far from the start of a line its level is looked for.
    pub fn level_search(self) -> LevelSearchLimit {
        self.level_search
    }

    /// Most rows in the window: with as many again on each side, they fit.
    pub(super) fn window_rows(self) -> usize {
        self.cache_rows / 4
    }

    /// Most memory for one row, so that `rows` of them fit.
    pub(super) fn row_bytes(self, rows: usize) -> usize {
        self.cache_bytes / rows.max(1)
    }
}

impl Default for RowLimits {
    fn default() -> Self {
        Self {
            text_bytes: DEFAULT_ROW_TEXT_BYTES,
            cache_bytes: DEFAULT_ROW_CACHE_BYTES,
            cache_rows: DEFAULT_ROW_CACHE_ROWS,
            level_search: LevelSearchLimit::default(),
        }
    }
}

/// A limit outside its allowed range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowLimitsError {
    name: &'static str,
    value: usize,
    min: usize,
    max: usize,
}

impl fmt::Display for RowLimitsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "invalid limit of {} {}: it must be between {} and {}",
            self.value, self.name, self.min, self.max
        )
    }
}

impl Error for RowLimitsError {}
