use std::ops::Range;

use crate::{LevelSearchLimit, Severity};

/// The word of a line that says how serious it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelInLine {
    /// Where the word is in the line, in bytes of its text.
    pub range: Range<usize>,
    /// What it means.
    pub severity: Severity,
}

/// Names of a field that holds a level, in lowercase.
const LEVEL_FIELDS: [&str; 6] = [
    "level",
    "lvl",
    "severity",
    "loglevel",
    "log_level",
    "levelname",
];

/// Words that belong to a time, so a level can follow them.
const WORDS_OF_A_TIME: [&str; 16] = [
    "AM", "PM", "Z", "UTC", "GMT", "CET", "CEST", "EST", "EDT", "CST", "CDT", "MST", "MDT", "PST",
    "PDT", "BST",
];

/// Finds the level word of a raw `line` without a profile, to colour it. The
/// spellings are those of [`Severity::from_text`].
///
/// A wrong result misleads, so a line in doubt has none:
///
/// - only the start of the line is looked at, up to `limit`;
/// - the level is a whole word of more than one letter. It is alone in square
///   brackets, in any case, or written in capitals;
/// - a word in capitals does not count behind an ordinary word, as in
///   `NO ERROR FOUND`, as the value of a field that is not named like a level,
///   or behind an unknown word in brackets that could be the level, such as
///   `[DEBUGVERBOSE]`;
/// - the first one counts.
///
/// So the lowercase level of `level=error` is not found. The time it takes
/// depends on `limit` and not on the length of the line.
pub fn find_level(line: &str, limit: LevelSearchLimit) -> Option<LevelInLine> {
    let mut only_brackets = false;
    for range in words(line, limit) {
        let word = line.get(range.clone())?;
        let before = line.get(..range.start)?;
        let after = line.get(range.end..)?;
        let is_capital = word.bytes().all(|byte| byte.is_ascii_uppercase());
        let is_bracketed = is_in_brackets(before, after, limit);
        let severity = Severity::from_text(word).filter(|_| word.len() > 1);
        match severity {
            Some(severity)
                if is_bracketed
                    || (is_capital && !only_brackets && stands_for_a_level(before, after)) =>
            {
                return Some(LevelInLine { range, severity });
            }
            None if is_bracketed && is_capital => only_brackets = true,
            _ => {}
        }
    }
    None
}

/// The words that end within the first characters of `line`.
fn words(line: &str, limit: LevelSearchLimit) -> impl Iterator<Item = Range<usize>> {
    // One more character tells whether the last word ends at the limit.
    let mut characters = line.char_indices().take(limit.get() + 1);
    let mut count = 0;
    std::iter::from_fn(move || {
        let mut start = None;
        loop {
            match characters.next() {
                Some((at, character)) => {
                    count += 1;
                    match (is_word_character(character), start) {
                        (true, None) => start = Some(at),
                        (false, Some(start)) => return Some(start..at),
                        _ => {}
                    }
                }
                // The line ends here, or the word goes on behind the limit.
                None if count > limit.get() => return None,
                None => return start.map(|start| start..line.len()),
            }
        }
    })
}

fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// Whether a word is alone in square brackets, also padded, and is no index
/// such as `levels[error]`.
fn is_in_brackets(before: &str, after: &str, limit: LevelSearchLimit) -> bool {
    let closes = after
        .chars()
        .take(limit.get())
        .find(|character| *character != ' ');
    let opens = before.trim_end_matches(' ').strip_suffix('[');
    closes == Some(']') && opens.is_some_and(|before| !ends_with_a_name(before))
}

/// Whether `before` ends like the name of something that is indexed or called.
fn ends_with_a_name(before: &str) -> bool {
    before.ends_with(|last: char| last.is_alphabetic() || last == '_')
}

/// Whether a level in capitals can be between `before` and `after`.
fn stands_for_a_level(before: &str, after: &str) -> bool {
    let ends = after.chars().next().is_none_or(|next| {
        next.is_whitespace() || matches!(next, ']' | ')' | '>' | '|' | ':' | ',' | ';' | '"')
    });
    ends && match before.chars().next_back() {
        None | Some('|' | ';' | ',' | ']' | ')' | '>') => true,
        Some('[' | '(' | '<') => {
            let before = before.trim_end_matches(['[', '(', '<']);
            !ends_with_a_name(before) && !follows_a_word(before)
        }
        Some(':') if before.trim_end_matches(':').ends_with(char::is_numeric) => true,
        Some(':' | '=' | '"') => is_behind_a_level_field(before),
        Some(last) => last.is_whitespace() && !follows_a_word(before),
    }
}

/// Whether the last thing in `before` is an ordinary word, as in a sentence.
fn follows_a_word(before: &str) -> bool {
    let last = before.split_whitespace().next_back().unwrap_or_default();
    let word = last.trim_end_matches(['.', ',']);
    !word.is_empty() && word.chars().all(char::is_alphabetic) && !WORDS_OF_A_TIME.contains(&word)
}

/// Whether `before` ends like `level=` or `"level": "`.
fn is_behind_a_level_field(before: &str) -> bool {
    let name = before
        .strip_suffix('"')
        .unwrap_or(before)
        .trim_end()
        .strip_suffix([':', '=']);
    let Some(name) = name else {
        return false;
    };
    let name = name.strip_suffix('"').unwrap_or(name);
    let word = name.rsplit(|character| !is_word_character(character));
    let word = word.into_iter().next().unwrap_or_default();
    LEVEL_FIELDS
        .iter()
        .any(|field| field.eq_ignore_ascii_case(word))
}
