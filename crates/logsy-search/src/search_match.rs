use logsy_model::ByteSpan;

/// One match in a source, located by original source bytes.
/// Ordered by position in the source: line, then match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SearchMatch {
    /// The 1-based physical line containing the match.
    pub line_number: u64,
    /// The whole line, terminator excluded.
    pub line: ByteSpan,
    /// The source bytes that the matched text was decoded from: for UTF-16
    /// sources, whole code units.
    pub matched: ByteSpan,
    /// The index of the include pattern that matched, in its
    /// [`Query`](crate::Query); 0 for a single-pattern search.
    pub pattern: usize,
}
