use std::error::Error;
use std::fmt;

use crate::TextLocation;

/// Where in a document a problem is: the key and, when known, its place in
/// the text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyLocation {
    /// The dotted path of the key, such as `fields[2].pattern`, or an empty
    /// string for a problem with the whole document.
    pub key: String,
    /// The place in the text, when known.
    pub at: Option<TextLocation>,
}

/// Written as `line 3, column 7: ` and `` `search.result_cap`: ``, each only
/// when known, to put before the problem itself.
impl fmt::Display for KeyLocation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(at) = self.at {
            write!(formatter, "line {}, column {}: ", at.line, at.column)?;
        }
        if !self.key.is_empty() {
            write!(formatter, "`{}`: ", self.key)?;
        }
        Ok(())
    }
}

/// Why a document was refused: what is wrong, at which key and where in the
/// text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentError {
    /// Where the problem is.
    pub location: KeyLocation,
    /// What is wrong.
    pub kind: DocumentErrorKind,
}

impl DocumentError {
    /// A problem with the whole document.
    pub(crate) fn of_document(at: Option<TextLocation>, kind: DocumentErrorKind) -> Self {
        Self {
            location: KeyLocation {
                key: String::new(),
                at,
            },
            kind,
        }
    }
}

impl fmt::Display for DocumentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{}", self.location, self.kind)
    }
}

impl Error for DocumentError {}

/// What is wrong with a document, whatever it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentErrorKind {
    /// The text is larger than the limit; it was not parsed.
    TooLarge {
        /// The text's length, in bytes.
        len: usize,
        /// The limit, in bytes.
        max: usize,
    },
    /// The text is not valid TOML.
    Syntax {
        /// The TOML parser's explanation.
        message: String,
    },
    /// The document is written for a schema version this Logsy does not read.
    UnsupportedSchemaVersion {
        /// The version in the document.
        found: i64,
        /// The version this Logsy reads.
        supported: u32,
    },
    /// A required key is missing.
    MissingKey,
    /// A value has the wrong TOML type.
    WrongType {
        /// The type expected.
        expected: &'static str,
        /// The type found.
        found: &'static str,
    },
    /// A key is not part of the schema here, often a typo.
    UnknownKey {
        /// The keys allowed in this table, comma-separated.
        allowed: String,
    },
    /// An integer does not fit in 64 bits.
    IntegerOverflow,
}

impl fmt::Display for DocumentErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { len, max } => {
                write!(
                    formatter,
                    "the file is {len} bytes, above the {max}-byte limit"
                )
            }
            Self::Syntax { message } => write!(
                formatter,
                "the file is not valid TOML: {}",
                message.trim_end()
            ),
            Self::UnsupportedSchemaVersion { found, supported } => {
                if *found > i64::from(*supported) {
                    write!(
                        formatter,
                        "the file uses schema version {found}, which is newer than this version \
                         of Logsy reads ({supported}): update Logsy to use it"
                    )
                } else {
                    write!(
                        formatter,
                        "schema version {found} does not exist: use schema_version = {supported}"
                    )
                }
            }
            Self::MissingKey => formatter.write_str("this required key is missing"),
            Self::WrongType { expected, found } => {
                write!(formatter, "expected {expected}, found {found}")
            }
            Self::UnknownKey { allowed } => write!(
                formatter,
                "unknown key; the keys allowed here are: {allowed}"
            ),
            Self::IntegerOverflow => formatter.write_str("the integer does not fit in 64 bits"),
        }
    }
}
