use logsy_search::SearchError;
use logsy_workspace::{HighlightRules, HighlightRulesError, HighlightRulesProblem};

use super::task_answer::{TaskAnswer, TaskFor};
use crate::{HighlightDraft, Highlights, TaskOutcome, UpdateKind, Workbench};

/// The checking of highlight rules that the user applies.
#[derive(Default)]
pub(super) struct State {
    /// The number of the last request; answers to older ones are dropped.
    asked: u64,
    is_applying: bool,
    /// How the last request ended, until it is taken.
    applied: Option<Result<(), String>>,
}

/// The user's highlight rules.
impl Workbench {
    /// Highlights every tab with `rules`, the most important first, or with
    /// none. A request of [`apply_highlights`](Self::apply_highlights) that
    /// has not ended is forgotten.
    ///
    /// # Errors
    ///
    /// As for [`HighlightRules::highlighter`]; a valid set is never refused.
    /// The rules in use stay then.
    pub fn set_highlight_rules(
        &mut self,
        rules: Option<HighlightRules>,
    ) -> Result<(), SearchError> {
        self.highlighting.asked += 1;
        self.highlighting.is_applying = false;
        self.highlights = rules.map(Highlights::new).transpose()?;
        Ok(())
    }

    /// The highlight rules in use.
    pub fn highlight_rules(&self) -> Option<&HighlightRules> {
        self.highlights.as_ref().map(Highlights::rules)
    }

    /// Checks `draft` on a worker, since it compiles every pattern, and then
    /// highlights every tab with it. Only the last request counts. The
    /// answer is in [`take_highlights_applied`](Self::take_highlights_applied).
    pub fn apply_highlights(&mut self, draft: &HighlightDraft) {
        self.highlighting.asked += 1;
        let asked = self.highlighting.asked;
        let (name, rules) = (draft.name.clone(), draft.rules());
        let limits = self.config.search.regex;
        let submitted = self.reads.submit(TaskFor::Highlights.view(), move |_| {
            let checked = HighlightRules::new(&name, rules, &limits).map_err(|error| why(&error));
            TaskOutcome::Completed(TaskAnswer::Highlights(asked, checked))
        });
        self.highlighting.applied = None;
        self.highlighting.is_applying = submitted.is_ok();
        if let Err(error) = submitted {
            self.highlighting.applied = Some(Err(error.to_string()));
        }
    }

    /// Forgets the request of [`apply_highlights`](Self::apply_highlights)
    /// that has not ended: its answer will change nothing.
    pub fn cancel_highlights(&mut self) {
        self.highlighting.asked += 1;
        self.highlighting.is_applying = false;
        self.highlighting.applied = None;
        self.reads.close_view(TaskFor::Highlights.view());
    }

    /// Whether rules are being checked.
    pub fn highlights_are_applying(&self) -> bool {
        self.highlighting.is_applying
    }

    /// How the last [`apply_highlights`](Self::apply_highlights) ended, once:
    /// the rules are in use, or why not. The rules in use before stay then.
    pub fn take_highlights_applied(&mut self) -> Option<Result<(), String>> {
        self.highlighting.applied.take()
    }

    /// Takes in the answer of a check of highlight rules.
    pub(super) fn receive_highlights(&mut self, kind: UpdateKind<TaskAnswer>) {
        let answer = match kind {
            UpdateKind::Finished(TaskOutcome::Completed(TaskAnswer::Highlights(
                asked,
                checked,
            ))) => {
                if asked != self.highlighting.asked {
                    return;
                }
                checked
            }
            UpdateKind::Finished(TaskOutcome::Panicked) => {
                Err("Logsy failed while it checked the rules; the console has the details".into())
            }
            UpdateKind::Finished(TaskOutcome::Cancelled | TaskOutcome::Completed(_))
            | UpdateKind::Partial(_)
            | UpdateKind::Progress(_) => return,
        };
        self.highlighting.is_applying = false;
        let applied = answer.and_then(|rules| {
            let highlights = Highlights::new(rules).map_err(|error| error.to_string())?;
            self.highlights = Some(highlights);
            Ok(())
        });
        self.highlighting.applied = Some(applied);
    }
}

/// Why rules cannot be used, in the words of the screen that edits them.
fn why(error: &HighlightRulesError) -> String {
    if let Some(HighlightRulesProblem::NoRules) = error.problem() {
        return "Add a rule, or turn highlighting off.".to_owned();
    }
    let (Some(location), Some(problem)) = (error.location(), error.problem()) else {
        return error.to_string();
    };
    // Keys are `name` and `rule[0].literal`.
    let rule = location
        .key
        .strip_prefix("rule[")
        .and_then(|rest| rest.split(']').next())
        .and_then(|index| index.parse::<usize>().ok());
    match rule {
        Some(index) => format!("Rule {}: {problem}", index + 1),
        None if location.key == "name" => format!("Name: {problem}"),
        None => problem.to_string(),
    }
}
