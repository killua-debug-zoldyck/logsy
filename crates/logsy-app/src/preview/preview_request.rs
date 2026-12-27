/// Where a preview starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewFrom {
    /// At the first line of the file.
    Start,
    /// At the line that is marked in a tab of the source.
    Marked,
}
