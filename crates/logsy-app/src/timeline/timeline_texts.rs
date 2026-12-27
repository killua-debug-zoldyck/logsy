//! The task that reads the first lines of the rows in view, of the timeline
//! or of a chart's records.

use std::sync::Arc;

use logsy_io::{PositionedReader, ResolvedEncoding};
use logsy_model::{ByteSpan, CancellationToken};

use crate::line_start::read_line_start;
use crate::{LineStart, ResultTextLimit};

/// Where the text of one row is.
pub(crate) struct RowSource {
    pub(crate) row: usize,
    pub(crate) reader: Arc<PositionedReader>,
    pub(crate) encoding: ResolvedEncoding,
    /// The whole event.
    pub(crate) span: ByteSpan,
}

/// The texts of rows, each with its row.
pub(crate) type RowTexts = Vec<(usize, Result<LineStart, String>)>;

/// The start of the first line of each row, at most `limit` bytes; `None` if
/// cancelled.
pub(crate) fn read_texts(
    rows: &[RowSource],
    limit: ResultTextLimit,
    cancel: &CancellationToken,
) -> Option<RowTexts> {
    rows.iter()
        .map(|row| (!cancel.is_cancelled()).then(|| (row.row, read(row, limit))))
        .collect()
}

fn read(row: &RowSource, limit: ResultTextLimit) -> Result<LineStart, String> {
    let line = read_line_start(&row.reader, row.encoding, row.span.start(), limit);
    let line = line.map_err(|error| error.to_string())?;
    // Looked at after reading, so that a file cut short before or while it
    // was read never gives an empty line.
    let len = row
        .reader
        .current_len()
        .map_err(|error| error.to_string())?;
    if len < row.span.end().get() {
        return Err("the file is shorter than when it was read".to_owned());
    }
    Ok(line)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use logsy_io::{EncodingChoice, ReadLimits, detect_source_encoding};
    use logsy_model::ByteOffset;

    use super::*;

    fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
        result.unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn a_row_beyond_the_end_of_its_file_is_said_and_not_shown_empty() {
        let path = std::env::temp_dir().join(format!("logsy-app-texts-{}.log", std::process::id()));
        must(fs::write(&path, "one\n"));
        let reader = must(PositionedReader::open(&path, ReadLimits::default()));
        let encoding = must(detect_source_encoding(&reader, EncodingChoice::Detect));
        let row = |end: u64| RowSource {
            row: 7,
            reader: Arc::new(must(reader.try_clone())),
            encoding,
            span: must(ByteSpan::new(ByteOffset::new(0), ByteOffset::new(end))),
        };
        let limit = ResultTextLimit::default();
        let cancel = CancellationToken::new();
        let texts = read_texts(&[row(4), row(9)], limit, &cancel);
        let _ = fs::remove_file(&path);
        let texts = texts.unwrap_or_default();
        assert_eq!(texts.len(), 2);
        assert_eq!(texts[0].0, 7);
        assert_eq!(
            texts[0].1.as_ref().map(|line| line.text.as_str()),
            Ok("one")
        );
        assert_eq!(
            texts[1].1,
            Err("the file is shorter than when it was read".to_owned())
        );
    }
}
