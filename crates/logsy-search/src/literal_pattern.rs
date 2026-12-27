/// Whether letter case must match.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CaseSensitivity {
    /// Letters match only in the same case.
    #[default]
    Sensitive,
    /// Letters match in any case: each character is compared by its
    /// lowercase form, where Unicode maps it to a single character.
    Insensitive,
}

/// A literal search pattern as the user entered it: the text is matched
/// exactly, with no special characters.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct LiteralPattern {
    /// The text to find. It must not be empty or contain a line terminator.
    pub text: String,
    /// Whether letter case must match.
    pub case: CaseSensitivity,
    /// Whether a match must be a whole word: where the pattern starts (or
    /// ends) with a word character, the text before (or after) the match must
    /// not be one. Word characters are Unicode letters and digits and `_`.
    pub whole_word: bool,
}
