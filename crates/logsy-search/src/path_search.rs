use std::path::Path;

use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
use logsy_model::CancellationToken;

use crate::{Query, SearchConfig, SearchError, SearchOutcome, SearchSink, search_source};

/// Opens the source at `path` read-only, detects its encoding from the byte
/// order mark and searches it with [`search_source`].
///
/// The reader uses the default read limits, which every valid
/// [`SearchConfig`] fits. An encoding override is not offered yet: it arrives
/// with the reader UI.
///
/// # Errors
///
/// Returns [`SearchError::Read`] if the source cannot be opened (the error
/// carries an `OpenFailure` reason) or its first bytes cannot be read, and
/// the errors of [`search_source`].
pub fn search_path(
    path: &Path,
    query: &Query,
    config: &SearchConfig,
    cancel: &CancellationToken,
    sink: &mut impl SearchSink,
) -> Result<SearchOutcome, SearchError> {
    let reader = PositionedReader::open(path, ReadLimits::default())?;
    let encoding = detect_source_encoding(&reader, EncodingChoice::Detect)?;
    search_source(&reader, encoding, query, config, cancel, sink)
}
