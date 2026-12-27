/// A text encoding Logsy can decode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SourceEncoding {
    /// UTF-8. Also the default for sources without a byte order mark, which
    /// covers ASCII.
    Utf8,
    /// UTF-16, little-endian.
    Utf16Le,
    /// UTF-16, big-endian.
    Utf16Be,
}

/// How a source's encoding is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EncodingChoice {
    /// From the byte order mark, or UTF-8 without one.
    #[default]
    Detect,
    /// The user's choice, whatever the byte order mark says.
    Override(SourceEncoding),
}
