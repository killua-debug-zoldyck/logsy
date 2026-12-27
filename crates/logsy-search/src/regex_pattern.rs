use crate::CaseSensitivity;

/// A regular expression search pattern as the user entered it, in the syntax
/// of the `regex` crate: Unicode-aware, no lookaround or backreferences, and
/// matching in time linear in the line length.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct RegexPattern {
    /// The regular expression. It must not be empty.
    pub pattern: String,
    /// Whether letter case must match. Insensitive matching uses Unicode
    /// simple case folding, as `(?i)` does.
    pub case: CaseSensitivity,
}
