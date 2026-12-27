//! The text that each thing of a record that is wrong was found in. The parser
//! says where it is; it is read here, in the task.

use logsy_io::{PositionedReader, ResolvedEncoding, read_text_prefix};
use logsy_model::ByteSpan;
use logsy_parser::{PreviewRecord, Previewed};

use crate::{LineStart, ResultTextLimit};

/// The start of each wrong text of one record, or why it cannot be read;
/// `None` for what is not wrong.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InvalidTexts {
    /// Of the timestamp.
    pub timestamp: Option<Result<LineStart, String>>,
    /// Of the level.
    pub severity: Option<Result<LineStart, String>>,
    /// Of each field, in the order of the profile.
    pub fields: Vec<Option<Result<LineStart, String>>>,
}

/// Reads the wrong texts of `record`, at most `limit` bytes of each.
pub(super) fn read_invalid_texts(
    reader: &PositionedReader,
    encoding: ResolvedEncoding,
    record: &PreviewRecord,
    limit: ResultTextLimit,
) -> InvalidTexts {
    let limit = limit.get().min(reader.limits().max_read_len());
    let read = |span: ByteSpan| {
        read_text_prefix(reader, span, encoding.encoding, limit)
            .map(|prefix| LineStart {
                text: prefix.text.text().to_owned(),
                is_cut_off: prefix.truncated,
            })
            .map_err(|error| error.to_string())
    };
    InvalidTexts {
        timestamp: invalid_span(&record.timestamp).map(read),
        severity: invalid_span(&record.severity).map(read),
        fields: record
            .fields
            .iter()
            .map(|field| invalid_span(field).map(read))
            .collect(),
    }
}

fn invalid_span<T, E>(found: &Previewed<T, E>) -> Option<ByteSpan> {
    match found {
        Previewed::Invalid { span, .. } => Some(*span),
        Previewed::Value { .. } | Previewed::Missing | Previewed::NotDefined => None,
    }
}
