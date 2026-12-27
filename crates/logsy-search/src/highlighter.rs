use std::convert::Infallible;
use std::ops::{ControlFlow, Range};

use logsy_io::TextPrefix;
use logsy_model::ByteSpan;

use crate::{HighlightLimit, Matcher, SearchError};

/// Most highlight rules that run on one line. **Provisional**: the product
/// owner must confirm it. Every rule runs on every line drawn.
pub const MAX_HIGHLIGHT_RULES: usize = 64;

/// The owner of a byte that no rule matched. Rules are numbered from 1 here,
/// so [`MAX_HIGHLIGHT_RULES`] must stay below 256.
const NO_RULE: u8 = 0;
const _: () = assert!(MAX_HIGHLIGHT_RULES < u8::MAX as usize);

/// The highlighted parts of one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineHighlights {
    /// The parts, in line order. They never overlap.
    pub spans: Vec<HighlightSpan>,
    /// Whether the line goes on after the examined part, so a match further
    /// on, or one that the cut runs through, is not highlighted (or not in
    /// full).
    pub partial: bool,
}

/// One highlighted part of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighlightSpan {
    /// The source bytes.
    pub span: ByteSpan,
    /// The index of the rule that decides how they look.
    pub rule: usize,
}

/// Finds what ordered rules highlight in one line. How a rule looks is not
/// decided here.
///
/// # Precedence
///
/// **The earlier rule wins.** Where matches of several rules overlap, each
/// byte belongs to the first rule in the list that matches it, and a later
/// rule keeps what is left of its match, on one side or both. Matches of one
/// rule that touch are one span. Empty matches highlight nothing.
#[derive(Clone, Debug)]
pub struct Highlighter {
    rules: Vec<Matcher>,
    limit: HighlightLimit,
}

impl Highlighter {
    /// A highlighter of compiled `rules`, the most important first, that
    /// examines at most `limit` bytes of each line.
    ///
    /// # Errors
    ///
    /// Returns [`SearchError::InvalidConfig`] for more than
    /// [`MAX_HIGHLIGHT_RULES`] rules.
    pub fn new(rules: Vec<Matcher>, limit: HighlightLimit) -> Result<Self, SearchError> {
        if rules.len() > MAX_HIGHLIGHT_RULES {
            return Err(SearchError::InvalidConfig {
                setting: "number of highlight rules",
                value: rules.len(),
                min: 0,
                max: MAX_HIGHLIGHT_RULES,
            });
        }
        Ok(Self { rules, limit })
    }

    /// The highlights of `line`, one line without its terminator, or the
    /// start of one, as `logsy_io::read_text_prefix` reads it for drawing.
    ///
    /// It reads nothing, runs every rule once over the examined part and
    /// takes one byte of memory per byte examined. Where the text is cut, `$`
    /// and `\b` match as at the end of a line.
    ///
    /// # Errors
    ///
    /// Returns [`SearchError::UnmappedMatch`] if a match cannot be mapped
    /// back to source bytes, which would be a bug.
    pub fn highlight(&self, line: &TextPrefix) -> Result<LineHighlights, SearchError> {
        let text = line.text.text();
        let examined = self.examined(text);
        let mut spans = Vec::new();
        for (rule, range) in self.ranges_in(text) {
            let unmapped = SearchError::UnmappedMatch {
                line_start: line.read.start(),
            };
            let span = line.text.map().source_span(range).ok_or(unmapped)?;
            spans.push(HighlightSpan { span, rule });
        }
        Ok(LineHighlights {
            spans,
            partial: line.truncated || examined.len() < text.len(),
        })
    }

    /// The same for a line that is decoded already, without its terminator: the
    /// parts of `text` that a rule highlights, in order, each with the index
    /// of the rule. Nothing after the examined part is highlighted.
    pub fn ranges_in(&self, text: &str) -> Vec<(usize, Range<usize>)> {
        let text = self.examined(text);
        let mut owners = vec![NO_RULE; text.len()];
        for (number, rule) in (NO_RULE + 1..).zip(&self.rules) {
            let ControlFlow::Continue(()) = rule.for_each_match(text, |range| {
                for owner in &mut owners[range] {
                    if *owner == NO_RULE {
                        *owner = number;
                    }
                }
                ControlFlow::<Infallible>::Continue(())
            });
        }
        let mut runs = Vec::new();
        let mut start = 0;
        for run in owners.chunk_by(|a, b| a == b) {
            let end = start + run.len();
            if let Some(rule) = usize::from(run[0]).checked_sub(usize::from(NO_RULE) + 1) {
                runs.push((rule, start..end));
            }
            start = end;
        }
        runs
    }

    fn examined<'t>(&self, text: &'t str) -> &'t str {
        &text[..text.floor_char_boundary(self.limit.get())]
    }
}
