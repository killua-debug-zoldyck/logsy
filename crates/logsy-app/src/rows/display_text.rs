use std::ops::Range;

/// Columns from one tab stop to the next.
pub const TAB_COLUMNS: usize = 4;

/// A part of a row's text as it is drawn. One character drawn is one column:
/// columns say how far a view is scrolled sideways, and are no measure of
/// width, because wide characters take more room.
///
/// - **A tab** is drawn as spaces up to the next tab stop.
/// - **Characters that cannot be seen** are drawn as their names, marked as
///   signs: control characters, direction marks and other invisible ones. So
///   they neither act on the view nor hide from the reader.
/// - Everything else is drawn as it is, U+FFFD for invalid bytes included.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayText {
    text: String,
    runs: Vec<DisplayRun>,
}

/// A run of drawn text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayRun {
    /// Where it is in the drawn text.
    pub drawn: Range<usize>,
    /// What it stands for in the row's text.
    pub source: Range<usize>,
    /// How it is drawn.
    pub kind: DisplayKind,
}

/// How a run is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayKind {
    /// The characters themselves.
    Plain,
    /// Spaces for a tab.
    Tab,
    /// The name of a character that cannot be seen.
    Sign,
}

impl DisplayText {
    /// The columns `first..first + count` of a row's `text`.
    pub fn new(text: &str, first: usize, count: usize) -> Self {
        let mut display = Self {
            text: String::new(),
            runs: Vec::new(),
        };
        let end = first.saturating_add(count);
        let mut column = 0;
        for (at, character) in text.char_indices() {
            if column >= end {
                break;
            }
            let source = at..at + character.len_utf8();
            let (kind, drawn) = drawn_as(character, column);
            let mut utf8 = [0; 4];
            let drawn = match &drawn {
                Some(drawn) => drawn.as_str(),
                None => character.encode_utf8(&mut utf8),
            };
            for part in drawn.chars() {
                if (first..end).contains(&column) {
                    display.push(part, &source, kind);
                }
                column += 1;
            }
        }
        display
    }

    /// How many columns all of `text` takes.
    pub fn columns(text: &str) -> usize {
        text.chars().fold(0, |column, character| {
            column + drawn_as(character, column).1.map_or(1, |drawn| drawn.len())
        })
    }

    /// The text to draw.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The place in the row's text of byte `drawn` of the drawn text. Inside
    /// something drawn for one character it is the nearer side of that
    /// character. `None` at or beyond the end of the drawn text.
    pub fn source_at(&self, drawn: usize) -> Option<usize> {
        let run = self.runs.iter().find(|run| drawn < run.drawn.end)?;
        let inside = drawn.saturating_sub(run.drawn.start);
        Some(match run.kind {
            DisplayKind::Plain => run.source.start + inside,
            DisplayKind::Tab | DisplayKind::Sign if 2 * inside < run.drawn.len() => {
                run.source.start
            }
            DisplayKind::Tab | DisplayKind::Sign => run.source.end,
        })
    }

    /// Where the place `source` in the row's text is in the drawn text; its
    /// start or its end for what is to the left or to the right of it.
    pub fn drawn_at(&self, source: usize) -> usize {
        let Some(run) = self.runs.iter().find(|run| source < run.source.end) else {
            return self.text.len();
        };
        match run.kind {
            DisplayKind::Plain => run.drawn.start + source.saturating_sub(run.source.start),
            DisplayKind::Tab | DisplayKind::Sign => run.drawn.start,
        }
    }

    /// Its runs, in order and without a gap.
    pub fn runs(&self) -> &[DisplayRun] {
        &self.runs
    }

    fn push(&mut self, part: char, source: &Range<usize>, kind: DisplayKind) {
        let start = self.text.len();
        self.text.push(part);
        let end = self.text.len();
        match self.runs.last_mut() {
            // A run of plain characters, or more of the same sign.
            Some(last)
                if last.kind == kind
                    && (last.source == *source
                        || (kind == DisplayKind::Plain && last.source.end == source.start)) =>
            {
                last.drawn.end = end;
                last.source.end = source.end;
            }
            _ => self.runs.push(DisplayRun {
                drawn: start..end,
                source: source.clone(),
                kind,
            }),
        }
    }
}

/// How `character` is drawn at `column`; `None` for the character itself.
fn drawn_as(character: char, column: usize) -> (DisplayKind, Option<String>) {
    if character == '\t' {
        let spaces = TAB_COLUMNS - column % TAB_COLUMNS;
        return (DisplayKind::Tab, Some(" ".repeat(spaces)));
    }
    match name_if_invisible(character) {
        Some(name) => (DisplayKind::Sign, Some(name)),
        None => (DisplayKind::Plain, None),
    }
}

/// The name of a character that draws nothing, or that changes how others are
/// drawn.
fn name_if_invisible(character: char) -> Option<String> {
    const C0: [&str; 32] = [
        "NUL", "SOH", "STX", "ETX", "EOT", "ENQ", "ACK", "BEL", "BS", "HT", "LF", "VT", "FF", "CR",
        "SO", "SI", "DLE", "DC1", "DC2", "DC3", "DC4", "NAK", "SYN", "ETB", "CAN", "EM", "SUB",
        "ESC", "FS", "GS", "RS", "US",
    ];
    if let Some(name) = C0.get(character as usize) {
        return Some((*name).to_owned());
    }
    if character == '\u{7F}' {
        return Some("DEL".to_owned());
    }
    let is_invisible = matches!(character,
        '\u{80}'..='\u{9F}'
        | '\u{AD}' // soft hyphen
        | '\u{61C}' // Arabic letter mark
        | '\u{115F}' | '\u{1160}' | '\u{3164}' | '\u{FFA0}' // Hangul fillers
        | '\u{180E}'
        | '\u{200B}'..='\u{200F}'
        | '\u{2028}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}'
        | '\u{FE00}'..='\u{FE0F}' // variation selectors
        | '\u{FEFF}'
        | '\u{FFF0}'..='\u{FFFB}'
        | '\u{E0000}'..='\u{E0FFF}');
    is_invisible.then(|| format!("U+{:04X}", character as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(text: &str) -> DisplayText {
        DisplayText::new(text, 0, usize::MAX)
    }

    #[test]
    fn ordinary_text_is_one_run() {
        let display = all("häß 漢字 \u{fffd}");
        assert_eq!(display.text(), "häß 漢字 \u{fffd}");
        let len = display.text().len();
        assert_eq!(
            display.runs(),
            [DisplayRun {
                drawn: 0..len,
                source: 0..len,
                kind: DisplayKind::Plain
            }]
        );
        assert!(all("").runs().is_empty());
    }

    #[test]
    fn a_tab_reaches_to_the_next_stop() {
        for (text, drawn) in [
            ("\tx", "    x"),
            ("a\tx", "a   x"),
            ("abc\tx", "abc x"),
            ("abcd\tx", "abcd    x"),
            ("\t\t", "        "),
        ] {
            assert_eq!(all(text).text(), drawn, "{text:?}");
        }
        let runs = all("a\tb").runs().to_vec();
        assert_eq!(runs.len(), 3);
        assert_eq!(
            (runs[1].drawn.clone(), runs[1].source.clone()),
            (1..4, 1..2)
        );
        assert_eq!(runs[1].kind, DisplayKind::Tab);
    }

    #[test]
    fn what_cannot_be_seen_is_named() {
        for (text, drawn) in [
            ("a\0b", "aNULb"),
            ("\x1b[31m", "ESC[31m"),
            ("\r", "CR"),
            ("\x7f\u{85}", "DELU+0085"),
            ("\u{202e}evil\u{2069}", "U+202EevilU+2069"),
            ("\u{feff}\u{200d}\u{ad}", "U+FEFFU+200DU+00AD"),
            ("\u{e0041}", "U+E0041"),
        ] {
            let display = all(text);
            assert_eq!(display.text(), drawn, "{text:?}");
            assert!(
                display
                    .runs()
                    .iter()
                    .any(|run| run.kind == DisplayKind::Sign)
            );
        }
        // The same letters in the log are no sign.
        assert_eq!(all("NUL").runs()[0].kind, DisplayKind::Plain);
    }

    #[test]
    fn places_lead_to_the_text_and_back() {
        let text = "a\tb漢\0c";
        let display = all(text);
        assert_eq!(display.text(), "a   b漢NULc");
        // The tab is drawn at 1..4, the name at 8..11.
        let to_text: Vec<_> = (0..=12).map(|drawn| display.source_at(drawn)).collect();
        let expected = [0, 1, 1, 2, 2, 3, 4, 5, 6, 6, 7, 7].map(Some);
        assert_eq!(to_text[..12], expected);
        assert_eq!(to_text[12], None);
        for (source, drawn) in [(0, 0), (1, 1), (2, 4), (3, 5), (6, 8), (7, 11), (8, 12)] {
            assert_eq!(display.drawn_at(source), drawn, "{source}");
        }
        // Only the columns from 5 on are in view.
        let part = DisplayText::new(text, 5, 2);
        assert_eq!(part.text(), "漢N");
        assert_eq!((part.drawn_at(0), part.drawn_at(8)), (0, 4));
        assert_eq!(part.source_at(0), Some(3));
        assert!(all("").source_at(0).is_none());
    }

    #[test]
    fn no_invisible_character_is_ever_drawn() {
        let every: String = ('\0'..=char::MAX)
            .filter(|c| c.is_control() || ('\u{2000}'..='\u{206F}').contains(c))
            .collect();
        let display = all(&every);
        let drawn = display.text();
        assert!(!drawn.chars().any(char::is_control));
        for mark in ['\u{200B}', '\u{200E}', '\u{202E}', '\u{2066}', '\u{2069}'] {
            assert!(!drawn.contains(mark), "{:x}", mark as u32);
        }
    }

    #[test]
    fn a_window_of_columns_cuts_anywhere_also_inside_a_sign() {
        let text = "ab\0\tcdef";
        let whole: Vec<char> = all(text).text().chars().collect();
        assert_eq!(DisplayText::columns(text), whole.len());
        for first in 0..=whole.len() + 1 {
            for count in 0..=whole.len() + 1 {
                let display = DisplayText::new(text, first, count);
                let expected: String = whole.iter().skip(first).take(count).collect();
                assert_eq!(display.text(), expected, "{first} {count}");
                let mut at = 0;
                for run in display.runs() {
                    assert_eq!(run.drawn.start, at, "a gap");
                    at = run.drawn.end;
                }
                assert_eq!(at, display.text().len());
            }
        }
    }
}
