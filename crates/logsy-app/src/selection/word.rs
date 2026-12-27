use std::ops::Range;

/// The word at byte `at` of `text`: letters, digits and underscores, or a run
/// of spaces, or one other character. At the end of `text` it is the last one.
pub fn word_at(text: &str, at: usize) -> Range<usize> {
    let start = text
        .char_indices()
        .map(|(start, character)| (start, start + character.len_utf8()))
        .find(|(_, end)| at < *end)
        .or_else(|| {
            let last = text.char_indices().next_back();
            last.map(|(start, _)| (start, text.len()))
        });
    let Some((start, end)) = start else {
        return 0..0;
    };
    let kind = text[start..end].chars().next().map(Kind::of);
    if kind == Some(Kind::Other) {
        return start..end;
    }
    let is_same = |character: &char| Some(Kind::of(*character)) == kind;
    let before: usize = text[..start]
        .chars()
        .rev()
        .take_while(is_same)
        .map(char::len_utf8)
        .sum();
    let after: usize = text[end..]
        .chars()
        .take_while(is_same)
        .map(char::len_utf8)
        .sum();
    start - before..end + after
}

#[derive(PartialEq)]
enum Kind {
    Word,
    Space,
    Other,
}

impl Kind {
    fn of(character: char) -> Self {
        if character.is_alphanumeric() || character == '_' {
            Self::Word
        } else if character.is_whitespace() {
            Self::Space
        } else {
            Self::Other
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_found_from_anywhere_in_it() {
        let text = "id=ab_9  größe.\u{fffd}";
        let found = |at| &text[word_at(text, at)];
        for (at, word) in [
            (0, "id"),
            (1, "id"),
            (2, "="),
            (3, "ab_9"),
            (6, "ab_9"),
            (7, "  "),
            (9, "größe"),
            (12, "größe"),
            (13, "größe"),
            (text.find('.').unwrap_or(0), "."),
            (text.len(), "\u{fffd}"),
        ] {
            assert_eq!(found(at), word, "at {at}");
        }
        assert_eq!(word_at("", 0), 0..0);
    }
}
