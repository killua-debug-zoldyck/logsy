use std::ops::{ControlFlow, Range};

use crate::{CaseSensitivity, LiteralPattern, PatternError};

/// A compiled [`LiteralPattern`]: finds non-overlapping matches, leftmost
/// first, within one line of decoded text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LiteralMatcher {
    needle: String,
    /// The needle's characters in folded case, for case-insensitive search.
    folded: Vec<char>,
    case: CaseSensitivity,
    whole_word: bool,
    starts_with_word: bool,
    ends_with_word: bool,
}

impl LiteralMatcher {
    pub(crate) fn new(pattern: &LiteralPattern) -> Result<Self, PatternError> {
        let needle = &pattern.text;
        if needle.is_empty() {
            return Err(PatternError::Empty);
        }
        if needle.contains(['\n', '\r']) {
            return Err(PatternError::ContainsLineTerminator);
        }
        Ok(Self {
            needle: needle.clone(),
            folded: needle.chars().map(fold).collect(),
            case: pattern.case,
            whole_word: pattern.whole_word,
            starts_with_word: needle.chars().next().is_some_and(is_word_char),
            ends_with_word: needle.chars().next_back().is_some_and(is_word_char),
        })
    }

    /// Calls `visit` with the text byte range of each match in `text`, in
    /// order, until it breaks.
    pub(crate) fn for_each_match<T>(
        &self,
        text: &str,
        mut visit: impl FnMut(Range<usize>) -> ControlFlow<T>,
    ) -> ControlFlow<T> {
        let mut from = 0;
        while let Some(found) = self.find_from(text, from) {
            if self.whole_word && !self.is_whole_word(text, &found) {
                // Retry one character later: a longer candidate may start
                // inside this one.
                from = found.start + text[found.start..].chars().next().map_or(1, char::len_utf8);
                continue;
            }
            // The needle is not empty, so `end > start` and the loop advances.
            from = found.end;
            visit(found)?;
        }
        ControlFlow::Continue(())
    }

    /// The first candidate match starting at or after text byte `from`.
    fn find_from(&self, text: &str, from: usize) -> Option<Range<usize>> {
        let rest = text.get(from..)?;
        match self.case {
            CaseSensitivity::Sensitive => rest
                .find(&self.needle)
                .map(|start| from + start..from + start + self.needle.len()),
            CaseSensitivity::Insensitive => rest.char_indices().find_map(|(start, _)| {
                let len = self.folded_prefix_len(&rest[start..])?;
                Some(from + start..from + start + len)
            }),
        }
    }

    /// The byte length of the start of `text` that equals the needle in
    /// folded case, if it does.
    fn folded_prefix_len(&self, text: &str) -> Option<usize> {
        let mut len = 0;
        let mut chars = text.chars();
        for wanted in &self.folded {
            let found = chars.next()?;
            if fold(found) != *wanted {
                return None;
            }
            len += found.len_utf8();
        }
        Some(len)
    }

    fn is_whole_word(&self, text: &str, found: &Range<usize>) -> bool {
        let before_ok = !self.starts_with_word
            || !text[..found.start]
                .chars()
                .next_back()
                .is_some_and(is_word_char);
        let after_ok =
            !self.ends_with_word || !text[found.end..].chars().next().is_some_and(is_word_char);
        before_ok && after_ok
    }
}

/// A character's lowercase form where Unicode maps it to one character; the
/// character itself otherwise (for example U+0130, whose lowercase is two
/// characters), so folding never changes the character count.
fn fold(character: char) -> char {
    let mut lower = character.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(single), None) => single,
        _ => character,
    }
}

fn is_word_char(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}
