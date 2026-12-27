use std::fs;
use std::ops::ControlFlow;

use logsy_model::CancellationToken;
use logsy_search::SearchConfig;
use logsy_workspace::{PreviewOutcome, preview_redaction};

use crate::support::{Source, find, literal, must, record, regex, rules, with_config};

const TEXT: &str = "09:15 login user=alice token=abc123\n  at Auth.check(abc123)\n09:16 ok\n";

#[test]
fn the_exact_spans_are_listed_and_nothing_is_written() {
    let source = Source::new(TEXT.as_bytes());
    let before = must(fs::metadata(&source.path).and_then(|data| data.modified()));
    let first_end = TEXT.find("\n09:16").expect("second record");
    let records = [
        record(0, first_end, 1, 2),
        record(first_end + 1, TEXT.len() - 1, 3, 1),
    ];
    let rules = rules(vec![
        regex("user=\\S+", "user=[USER]"),
        literal("abc123", "[TOKEN]"),
    ]);

    let listed = source.preview(&records, &rules);

    let user = find(TEXT, "user=alice");
    let token = find(TEXT, "abc123");
    let trace = find(TEXT, "check(abc123)");
    assert_eq!(
        listed,
        [
            (0, 1, user.0, user.1, vec![0]),
            (0, 1, token.0, token.1, vec![1]),
            (0, 2, trace.0 + 6, trace.1 - 1, vec![1]),
        ]
    );
    assert_eq!(must(fs::read_dir(&source.folder)).count(), 1);
    assert_eq!(must(fs::read(&source.path)), TEXT.as_bytes());
    let after = must(fs::metadata(&source.path).and_then(|data| data.modified()));
    assert_eq!(after, before);
}

#[test]
fn each_listed_redaction_says_what_replaces_it() {
    let source = Source::new(b"a=1 b=2\n");
    let rules = rules(vec![regex("a=\\d", "[A]"), regex("b=\\d", "")]);
    let mut replacements = Vec::new();
    must(preview_redaction(
        &[source.evidence()],
        &[record(0, 7, 1, 1)],
        &rules,
        &CancellationToken::new(),
        |found| {
            replacements.push(found.replacement.to_owned());
            ControlFlow::Continue(())
        },
    ));
    assert_eq!(replacements, ["[A]", ""]);
}

#[test]
fn overlapping_matches_become_one_redaction_that_covers_them_all() {
    let text = "key=secret-value-extra end\n";
    let source = Source::new(text.as_bytes());
    let rules = rules(vec![
        literal("value-extra", "[2]"),
        literal("secret-value", "[1]"),
        literal("secret", "[3]"),
        literal(" end", "[4]"),
    ]);
    let listed = source.preview(&[record(0, text.len() - 1, 1, 1)], &rules);
    let whole = find(text, "secret-value-extra");
    let end = find(text, " end");
    // One span for the three overlapping matches; a match that only touches
    // it stays its own.
    assert_eq!(
        listed,
        [
            (0, 1, whole.0, whole.1, vec![0, 1, 2]),
            (0, 1, end.0, end.1, vec![3]),
        ]
    );
}

#[test]
fn matches_do_not_depend_on_how_the_source_is_read() {
    let source = Source::new(TEXT.as_bytes());
    let end = TEXT.len() - 1;
    let of = |chunk| {
        let config = must(SearchConfig::new(chunk, 1_000));
        let rules = with_config(vec![literal("abc123", "x")], config);
        source.preview(&[record(0, end, 1, 3)], &rules)
    };
    let whole = of(4_096);
    assert_eq!(whole.len(), 2);
    for chunk in [1, 2, 3, 7, 40] {
        assert_eq!(of(chunk), whole, "chunk {chunk}");
    }
}

#[test]
fn only_the_records_bytes_are_looked_at() {
    // The record ends inside the line, before the second secret.
    let text = "secret here and secret there\n";
    let source = Source::new(text.as_bytes());
    let rules = rules(vec![literal("secret", "x")]);
    assert_eq!(
        source.preview(&[record(0, 18, 1, 1)], &rules),
        [(0, 1, 0, 6, vec![0])]
    );
    assert_eq!(
        source.preview(&[record(7, 28, 1, 1)], &rules),
        [(0, 1, 16, 22, vec![0])]
    );
}

#[test]
fn a_preview_can_be_stopped_or_cancelled() {
    let source = Source::new(b"x x x\n");
    let records = [record(0, 5, 1, 1)];
    let rules = rules(vec![literal("x", "y")]);
    let run = |cancel: &CancellationToken, flow: ControlFlow<()>| {
        must(preview_redaction(
            &[source.evidence()],
            &records,
            &rules,
            cancel,
            |_| flow,
        ))
    };
    let cancel = CancellationToken::new();
    assert_eq!(
        run(&cancel, ControlFlow::Break(())),
        PreviewOutcome::Stopped { redactions: 1 }
    );
    cancel.cancel();
    assert_eq!(
        run(&cancel, ControlFlow::Continue(())),
        PreviewOutcome::Cancelled { redactions: 0 }
    );
}
