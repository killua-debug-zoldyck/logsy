//! When a suggestion is made again.

use std::fs;

use logsy_app::{ReadingChoice, ReadingSuggestion, Suggested};
use logsy_model::SourceId;
use logsy_parser::BuiltinProfile;

use crate::support::{Bench, json_line, must, some, text_line};

fn answer(bench: &mut Bench, source: SourceId) -> Suggested {
    bench.wait("a suggestion", |bench| {
        !matches!(bench.suggestion(source), None | Some(Suggested::Waiting))
    });
    some(bench.bench().suggestion(source).cloned())
}

fn ask(bench: &mut Bench, source: SourceId) -> ReadingSuggestion {
    bench.bench().suggest_reading(source);
    match answer(bench, source) {
        Suggested::Ready(suggestion) => *suggestion,
        other => panic!("{other:?}"),
    }
}

fn log(contents: &str) -> (Bench, SourceId) {
    let mut bench = Bench::new();
    let source = bench.log("app.log", contents, ReadingChoice::default());
    (bench, source)
}

/// Asking again would put the state back to waiting.
fn assert_not_asked_again(bench: &mut Bench, source: SourceId) {
    let before = bench.bench().suggestion(source).cloned();
    for _ in 0..3 {
        bench.bench().suggest_reading(source);
        assert_eq!(bench.bench().suggestion(source).cloned(), before);
        bench.frame();
    }
}

#[test]
fn a_file_that_grew_since_nothing_was_found_is_looked_at_again() {
    let (mut bench, source) = log("");
    assert_eq!(ask(&mut bench, source).profile, None);
    assert_not_asked_again(&mut bench, source);
    bench.append("app.log", &text_line(0, "INFO", "a"));
    bench.settle();
    assert_eq!(
        ask(&mut bench, source).profile,
        Some(BuiltinProfile::GenericText)
    );
    // What was found stays.
    bench.append("app.log", &text_line(1, "INFO", "b"));
    bench.settle();
    assert_not_asked_again(&mut bench, source);
}

#[test]
fn a_file_larger_than_what_is_looked_at_is_not_looked_at_again() {
    let (mut bench, source) = log(&"noise\n".repeat(20_000));
    assert_eq!(ask(&mut bench, source).profile, None);
    bench.append("app.log", "more noise\n");
    bench.settle();
    assert_not_asked_again(&mut bench, source);
}

#[test]
fn a_failed_read_is_asked_again_after_a_while() {
    let (mut bench, source) = log(&text_line(0, "INFO", "a"));
    // Windows refuses to read a part that another handle holds locked.
    let holder = must(fs::File::open(bench.folder.join("app.log")));
    must(holder.lock());
    bench.bench().suggest_reading(source);
    let failed = answer(&mut bench, source);
    assert!(matches!(failed, Suggested::Failed(_)), "{failed:?}");
    must(holder.unlock());
    assert_not_asked_again(&mut bench, source);
    bench.wait("another try", |bench| {
        bench.suggest_reading(source);
        matches!(bench.suggestion(source), Some(Suggested::Ready(_)))
    });
}

#[test]
fn the_suggestion_of_a_replaced_file_is_not_offered_for_the_new_one() {
    let (mut bench, source) = log(&text_line(0, "INFO", "a"));
    assert_eq!(
        ask(&mut bench, source).profile,
        Some(BuiltinProfile::GenericText)
    );
    let path = bench.folder.join("app.log");
    must(fs::rename(&path, path.with_extension("old")));
    bench.write("app.log", &json_line(0, "info", "new"));
    bench.wait("the old one to be dropped", |bench| {
        bench.suggestion(source).is_none()
    });
    assert_eq!(
        ask(&mut bench, source).profile,
        Some(BuiltinProfile::JsonLines)
    );
}
