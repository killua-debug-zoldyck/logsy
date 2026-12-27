//! What the user's highlight rules mark in the rows of the log.

use std::cell::RefCell;

use logsy_app::{HighlightDraft, RowSlot, Workbench};
use logsy_search::{CaseSensitivity, LiteralPattern, RegexLimits};
use logsy_workspace::{HighlightRule, HighlightRules, HighlightStyle, PatternSpec};

use crate::support::{Bench, must, rotate, some};

fn rule(text: &str, style: HighlightStyle) -> HighlightRule {
    HighlightRule {
        pattern: PatternSpec::Literal(LiteralPattern {
            text: text.to_owned(),
            case: CaseSensitivity::Insensitive,
            whole_word: false,
        }),
        style,
    }
}

fn rules(rules: Vec<HighlightRule>) -> HighlightRules {
    must(HighlightRules::new("Test", rules, &RegexLimits::default()))
}

/// The highlights in each row in view, as a window asks for them.
fn highlights(workbench: &mut Workbench) -> Vec<Vec<(HighlightStyle, usize, usize)>> {
    let view = some(workbench.view());
    let tab = view.tab;
    let generation = view.now.index.generation();
    let highlights = some(view.highlights);
    let window = view.rows.window();
    while highlights.mark_rows(tab, generation, &window) {}
    let rows = window.iter().map(|slot| match slot {
        RowSlot::Read { row, .. } => highlights
            .marks_in(row)
            .iter()
            .map(|(rule, range)| (some(highlights.style_of(*rule)), range.start, range.end))
            .collect(),
        RowSlot::Waiting => panic!("a row is missing"),
    });
    rows.collect()
}

#[test]
fn without_rules_nothing_is_highlighted() {
    let mut bench = Bench::showing("a timeout\n");
    assert!(bench.bench().highlight_rules().is_none());
    assert!(some(bench.bench().view()).highlights.is_none());
}

#[test]
fn each_part_has_the_style_of_the_first_rule_that_matches_it() {
    let mut bench = Bench::showing("db timeout\nok\r\nslow db\n");
    let set = rules(vec![
        rule("timeout", HighlightStyle::Critical),
        rule("db timeout", HighlightStyle::Muted),
        rule("ok", HighlightStyle::Positive),
    ]);
    must(bench.bench().set_highlight_rules(Some(set)));
    assert_eq!(some(bench.bench().highlight_rules()).name(), "Test");
    assert_eq!(
        highlights(bench.bench()),
        [
            vec![
                (HighlightStyle::Muted, 0, 3),
                (HighlightStyle::Critical, 3, 10)
            ],
            vec![(HighlightStyle::Positive, 0, 2)],
            vec![],
        ]
    );
}

#[test]
fn new_rules_replace_the_old_ones_and_none_remove_them() {
    let mut bench = Bench::showing("error\n");
    must(
        bench
            .bench()
            .set_highlight_rules(Some(rules(vec![rule("err", HighlightStyle::Notice)]))),
    );
    assert_eq!(
        highlights(bench.bench()),
        [vec![(HighlightStyle::Notice, 0, 3)]]
    );
    must(
        bench
            .bench()
            .set_highlight_rules(Some(rules(vec![rule("ror", HighlightStyle::Important)]))),
    );
    assert_eq!(
        highlights(bench.bench()),
        [vec![(HighlightStyle::Important, 2, 5)]]
    );
    must(bench.bench().set_highlight_rules(None));
    assert!(some(bench.bench().view()).highlights.is_none());
}

#[test]
fn a_line_that_grew_is_looked_through_again() {
    let mut bench = Bench::showing("a\nb");
    must(
        bench
            .bench()
            .set_highlight_rules(Some(rules(vec![rule("hit", HighlightStyle::Notice)]))),
    );
    assert_eq!(highlights(bench.bench()), [vec![], vec![]]);
    bench.append("app.log", " hit\n");
    bench.wait("the rest of the line", |bench| {
        bench.view().is_some_and(|view| {
            let window = view.rows.window();
            matches!(window.get(1), Some(RowSlot::Read { row, .. }) if row.text() == "b hit")
        })
    });
    assert_eq!(
        highlights(bench.bench())[1],
        vec![(HighlightStyle::Notice, 2, 5)]
    );
}

#[test]
fn a_replaced_file_of_the_same_length_is_looked_through_again() {
    let mut bench = Bench::showing("aaa hit\n");
    must(
        bench
            .bench()
            .set_highlight_rules(Some(rules(vec![rule("hit", HighlightStyle::Notice)]))),
    );
    assert_eq!(
        highlights(bench.bench()),
        [vec![(HighlightStyle::Notice, 4, 7)]]
    );
    let before = some(bench.bench().view()).now.index.generation();
    rotate(&bench.folder.join("app.log"), "hit aaa\n");
    bench.wait("the new file", |bench| {
        bench.view().is_some_and(|view| {
            let window = view.rows.window();
            view.now.index.generation() != before
                && matches!(window.first(), Some(RowSlot::Read { row, .. }) if row.text() == "hit aaa")
        })
    });
    assert_eq!(
        highlights(bench.bench()),
        [vec![(HighlightStyle::Notice, 0, 3)]]
    );
}

#[test]
fn one_frame_looks_through_a_bounded_amount_of_text() {
    let line = format!("{}hit\n", "x".repeat(16_000));
    let mut bench = Bench::showing(line.repeat(40));
    must(
        bench
            .bench()
            .set_highlight_rules(Some(rules(vec![rule("hit", HighlightStyle::Notice)]))),
    );
    let view = some(bench.bench().view());
    let (tab, generation) = (view.tab, view.now.index.generation());
    let highlights = some(view.highlights);
    let window = view.rows.window();
    assert!(
        highlights.mark_rows(tab, generation, &window),
        "20 rows of 16 KB are too many"
    );
    assert!(!highlights.mark_rows(tab, generation, &window));
}

fn draft_of(rules: &[(&str, bool, HighlightStyle)]) -> HighlightDraft {
    let mut draft = HighlightDraft::default();
    for (text, is_regex, style) in rules {
        draft.add();
        let last = some(draft.rules.last_mut());
        last.input.text = (*text).to_owned();
        last.input.is_regex = *is_regex;
        last.style = *style;
    }
    draft
}

/// Applies `draft` and waits for the answer.
fn apply(bench: &mut Bench, draft: &HighlightDraft) -> Result<(), String> {
    bench.bench().apply_highlights(draft);
    wait_for_answer(bench)
}

fn wait_for_answer(bench: &mut Bench) -> Result<(), String> {
    let answer = RefCell::new(None);
    bench.wait("the rules", |bench| {
        let taken = bench.take_highlights_applied();
        let mut answer = answer.borrow_mut();
        *answer = answer.take().or(taken);
        answer.is_some()
    });
    some(answer.into_inner())
}

#[test]
fn applied_rules_are_compiled_on_a_worker_and_then_in_use() {
    let mut bench = Bench::showing("db timeout\n");
    let draft = draft_of(&[("time\\w+", true, HighlightStyle::Critical)]);
    assert!(!bench.bench().highlights_are_applying());
    bench.bench().apply_highlights(&draft);
    assert!(bench.bench().highlights_are_applying());
    assert_eq!(wait_for_answer(&mut bench), Ok(()));
    assert!(!bench.bench().highlights_are_applying());
    assert_eq!(
        highlights(bench.bench()),
        [vec![(HighlightStyle::Critical, 3, 10)]]
    );
}

#[test]
fn a_rule_that_cannot_be_used_is_named_and_the_rules_in_use_stay() {
    let mut bench = Bench::showing("db timeout\n");
    let good = draft_of(&[("db", false, HighlightStyle::Notice)]);
    assert_eq!(apply(&mut bench, &good), Ok(()));
    let bad = draft_of(&[
        ("db", false, HighlightStyle::Notice),
        ("(time", true, HighlightStyle::Critical),
    ]);
    let refused = apply(&mut bench, &bad);
    let Err(reason) = refused else {
        panic!("{refused:?}");
    };
    assert!(reason.starts_with("Rule 2: "), "{reason}");
    assert_eq!(
        highlights(bench.bench()),
        [vec![(HighlightStyle::Notice, 0, 2)]]
    );
    let empty = draft_of(&[]);
    assert_eq!(
        apply(&mut bench, &empty),
        Err("Add a rule, or turn highlighting off.".to_owned())
    );
    let mut unnamed = good.clone();
    unnamed.name = " ".to_owned();
    let refused = apply(&mut bench, &unnamed);
    assert!(
        refused
            .as_ref()
            .is_err_and(|reason| reason.starts_with("Name: ")),
        "{refused:?}"
    );
}

#[test]
fn only_the_last_rules_applied_are_used() {
    let mut bench = Bench::showing("db timeout\n");
    let first = draft_of(&[("db", false, HighlightStyle::Notice)]);
    let last = draft_of(&[("timeout", false, HighlightStyle::Positive)]);
    bench.bench().apply_highlights(&first);
    bench.bench().apply_highlights(&last);
    let answers = RefCell::new(Vec::new());
    bench.wait("the rules", |bench| {
        answers.borrow_mut().extend(bench.take_highlights_applied());
        !bench.highlights_are_applying()
    });
    assert_eq!(answers.into_inner(), [Ok(())]);
    assert_eq!(
        highlights(bench.bench()),
        [vec![(HighlightStyle::Positive, 3, 10)]]
    );
}

#[test]
fn a_draft_of_the_rules_in_use_gives_them_back() {
    let mut bench = Bench::showing("db timeout\n");
    let draft = draft_of(&[
        ("db", false, HighlightStyle::Notice),
        ("t.*t", true, HighlightStyle::Muted),
    ]);
    assert_eq!(apply(&mut bench, &draft), Ok(()));
    let again = HighlightDraft::of(bench.bench().highlight_rules());
    assert_eq!(again, draft);
    assert_eq!(HighlightDraft::of(None), HighlightDraft::default());
}

#[test]
fn a_cancelled_check_never_changes_the_rules_in_use() {
    let mut bench = Bench::showing("db timeout\n");
    let first = draft_of(&[("db", false, HighlightStyle::Notice)]);
    assert_eq!(apply(&mut bench, &first), Ok(()));
    let other = draft_of(&[("timeout", false, HighlightStyle::Positive)]);
    bench.bench().apply_highlights(&other);
    bench.bench().cancel_highlights();
    assert!(!bench.bench().highlights_are_applying());
    // Nothing is there to wait for: the answer, if it comes, must change
    // nothing. Long enough for a check of one literal to end.
    for _ in 0..50 {
        bench.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(bench.bench().take_highlights_applied(), None);
    assert_eq!(
        highlights(bench.bench()),
        [vec![(HighlightStyle::Notice, 0, 2)]]
    );
    // Rules can be applied again.
    assert_eq!(apply(&mut bench, &other), Ok(()));
    assert_eq!(
        highlights(bench.bench()),
        [vec![(HighlightStyle::Positive, 3, 10)]]
    );
}

#[test]
fn rules_set_while_a_check_runs_are_not_replaced_by_its_answer() {
    let mut bench = Bench::showing("db timeout\n");
    let checked = draft_of(&[("timeout", false, HighlightStyle::Positive)]);
    bench.bench().apply_highlights(&checked);
    must(
        bench
            .bench()
            .set_highlight_rules(Some(rules(vec![rule("db", HighlightStyle::Notice)]))),
    );
    assert!(!bench.bench().highlights_are_applying());
    // Nothing is there to wait for: the answer, if it comes, must change
    // nothing. Long enough for a check of one literal to end.
    for _ in 0..50 {
        bench.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(bench.bench().take_highlights_applied(), None);
    assert_eq!(
        highlights(bench.bench()),
        [vec![(HighlightStyle::Notice, 0, 2)]]
    );
}
