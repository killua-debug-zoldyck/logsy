//! The highlight rules that the user edits before applying them.

use logsy_app::HighlightDraft;
use logsy_workspace::HighlightStyle;

fn texts(draft: &HighlightDraft) -> Vec<&str> {
    draft
        .rules
        .iter()
        .map(|rule| rule.input.text.as_str())
        .collect()
}

fn draft(texts: &[&str]) -> HighlightDraft {
    let mut draft = HighlightDraft::default();
    for text in texts {
        draft.add();
        if let Some(rule) = draft.rules.last_mut() {
            rule.input.text = (*text).to_owned();
        }
    }
    draft
}

#[test]
fn a_new_draft_is_named_and_empty_and_a_new_rule_is_a_notice() {
    let mut draft = HighlightDraft::default();
    assert_eq!(draft.name, "Highlights");
    assert!(draft.rules.is_empty());
    draft.add();
    assert_eq!(draft.rules.len(), 1);
    assert_eq!(draft.rules[0].style, HighlightStyle::Notice);
    assert!(draft.rules[0].input.text.is_empty());
}

#[test]
fn rules_move_up_and_down_and_not_beyond_the_ends() {
    let mut draft = draft(&["a", "b", "c"]);
    assert!(draft.move_up(2));
    assert_eq!(texts(&draft), ["a", "c", "b"]);
    assert!(draft.move_down(0));
    assert_eq!(texts(&draft), ["c", "a", "b"]);
    assert!(!draft.move_up(0));
    assert!(!draft.move_down(2));
    assert!(!draft.move_up(7));
    assert!(!draft.move_down(7));
    assert_eq!(texts(&draft), ["c", "a", "b"]);
}

#[test]
fn a_rule_is_removed_and_a_missing_one_is_not() {
    let mut draft = draft(&["a", "b"]);
    assert!(!draft.remove(2));
    assert!(draft.remove(0));
    assert_eq!(texts(&draft), ["b"]);
}

#[test]
fn no_more_rules_are_added_than_can_run() {
    let mut draft = HighlightDraft::default();
    for _ in 0..logsy_search::MAX_HIGHLIGHT_RULES {
        assert!(draft.add());
    }
    assert!(!draft.add());
    assert_eq!(draft.rules.len(), logsy_search::MAX_HIGHLIGHT_RULES);
}
