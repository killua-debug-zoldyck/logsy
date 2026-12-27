use std::ops::Range;

use logsy_model::FileGeneration;
use logsy_search::{HighlightLimit, Highlighter, SearchError};
use logsy_workspace::{HighlightRules, HighlightStyle};

use crate::row_marks::RowMarks;
use crate::{Row, RowSlot, TabId};

/// The user's highlight rules (ADR 0020) and what they mark in the
/// rows in view, without drawing.
///
/// Only the rows of one tab and one file generation are kept: those of the
/// last window marked.
#[derive(Debug)]
pub struct Highlights {
    rules: HighlightRules,
    highlighter: Highlighter,
    /// Whose rows `marks` holds.
    marked: Option<(TabId, FileGeneration)>,
    /// Each part with the index of its rule.
    marks: RowMarks<(usize, Range<usize>)>,
}

impl Highlights {
    /// What `rules` mark, in at most [`HighlightLimit::default`] bytes of each
    /// line.
    ///
    /// # Errors
    ///
    /// As for [`HighlightRules::highlighter`]; a valid set is never refused.
    pub(crate) fn new(rules: HighlightRules) -> Result<Self, SearchError> {
        let highlighter = rules.highlighter(HighlightLimit::default())?;
        Ok(Self {
            rules,
            highlighter,
            marked: None,
            marks: RowMarks::default(),
        })
    }

    /// The rules.
    pub fn rules(&self) -> &HighlightRules {
        &self.rules
    }

    /// The style of the rule with index `rule`.
    pub fn style_of(&self, rule: usize) -> Option<HighlightStyle> {
        self.rules.rules().get(rule).map(|rule| rule.style)
    }

    /// Finds what the rules mark in the rows of `window`, of `tab` in
    /// `generation`. Returns whether some are left for the next frame.
    pub fn mark_rows(
        &mut self,
        tab: TabId,
        generation: FileGeneration,
        window: &[RowSlot<'_>],
    ) -> bool {
        // The same offsets mean other text in another tab or generation.
        if self.marked != Some((tab, generation)) {
            self.marked = Some((tab, generation));
            self.marks = RowMarks::default();
        }
        let highlighter = &self.highlighter;
        self.marks
            .update(window, |text| highlighter.ranges_in(text))
    }

    /// The parts of the text of `row` that a rule marks, in order, each with
    /// the index of its rule, after [`mark_rows`](Self::mark_rows).
    pub fn marks_in(&self, row: &Row) -> &[(usize, Range<usize>)] {
        self.marks.of(row)
    }
}
