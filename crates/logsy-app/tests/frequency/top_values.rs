//! The top occurrences of a field, counted with the events once a
//! field is given: exact counts over every event of the counted sources,
//! ties by first occurrence, and totals that add up.

use logsy_app::{FrequencyChoice, Progress, TOP_VALUES};

use crate::support::{
    Bench, forty_minutes_for, json, json_line, must, some, text_in_utc, text_line,
};

fn of(field: &str) -> FrequencyChoice {
    FrequencyChoice {
        top_field: Some(field.to_owned()),
        ..forty_minutes_for(None)
    }
}

#[test]
fn values_are_ranked_by_exact_count_with_ties_in_order_of_first_occurrence() {
    let mut bench = Bench::new();
    let mut text = String::new();
    // "a" and "c" three times each, "a" first in the file; "b" twice.
    for (seconds, message) in [
        (1, "b"),
        (2, "a"),
        (3, "c"),
        (4, "c"),
        (5, "a"),
        (6, "b"),
        (7, "c"),
    ] {
        text.push_str(&json_line(seconds, "info", message));
    }
    // Out of the range: still counted, top values are of every event.
    text.push_str(&json_line(3_000, "info", "a"));
    // No message at all.
    text.push_str("{\"timestamp\":\"2026-03-01T09:15:09.000Z\",\"level\":\"info\"}\n");
    let a = bench.log("a.log", &text, json());
    bench.count_with(of("message"));
    let counted = bench.counted();
    let top = must(some(counted.top()).as_ref());
    assert_eq!(top.field(), "message");
    let ranked: Vec<_> = top
        .values()
        .entries()
        .iter()
        .map(|one| (one.value.as_str(), one.count))
        .collect();
    assert_eq!(ranked, [("a", 3), ("c", 3), ("b", 2)]);
    assert_eq!(top.values().entries()[0].first.provenance().source(), a);
    assert_eq!(top.values().with_value(), 8);
    assert_eq!(top.values().missing(), 1);
    assert_eq!(top.values().not_shown(), 0);
    assert!(top.not_defined().is_empty());
}

#[test]
fn only_the_first_values_are_shown_and_the_rest_are_counted() {
    let mut bench = Bench::new();
    let text: String = (0..(TOP_VALUES as u32 + 5))
        .flat_map(|index| {
            // Value `index` occurs `index + 1` times.
            (0..=index).map(move |_| json_line(index, "info", &format!("v{index}")))
        })
        .collect();
    bench.log("a.log", &text, json());
    bench.count_with(of("message"));
    let counted = bench.counted();
    let top = must(some(counted.top()).as_ref()).values();
    assert_eq!(top.entries().len(), TOP_VALUES);
    assert_eq!(top.entries()[0].value, format!("v{}", TOP_VALUES + 4));
    // The five least frequent: 1 + 2 + 3 + 4 + 5 events.
    assert_eq!(top.not_shown(), 15);
    let shown: u64 = top.entries().iter().map(|one| one.count).sum();
    assert_eq!(
        shown + top.not_shown() + top.untracked() + top.too_long(),
        top.with_value()
    );
}

#[test]
fn a_source_without_the_field_is_named_and_the_others_are_counted() {
    let mut bench = Bench::new();
    bench.log("a.log", &json_line(1, "info", "x"), json());
    let b = bench.log(
        "b.log",
        &text_line(1, "INFO", "message here"),
        text_in_utc(),
    );
    bench.count_with(of("message"));
    let counted = bench.counted();
    let top = must(some(counted.top()).as_ref());
    assert_eq!(top.values().with_value(), 1);
    assert_eq!(top.not_defined(), [(b, "b.log".to_owned())]);
}

#[test]
fn without_a_field_nothing_more_is_read_and_with_one_one_pass_more() {
    let mut bench = Bench::new();
    let text: String = (0..500)
        .map(|index| json_line(index % 60, "info", "m"))
        .collect();
    bench.log("a.log", &text, json());
    let length = must(std::fs::metadata(bench.folder.join("a.log"))).len();
    bench.count_with(forty_minutes_for(None));
    assert!(bench.counted().top().is_none());
    bench.bench().set_frequency_choice(of("message"));
    bench.wait_for_end();
    let done = Progress {
        completed: 2 * length,
        total: Some(2 * length),
    };
    assert_eq!(bench.counted().progress(), done);
    // An empty field is none.
    bench.bench().set_frequency_choice(of("  "));
    bench.wait_for_end();
    assert!(bench.counted().top().is_none());
}

#[test]
fn a_new_field_replaces_the_count_of_the_old_one() {
    let mut bench = Bench::new();
    let text: String = (0..20_000)
        .map(|index| json_line(index % 60, "info", "m"))
        .collect();
    bench.log("a.log", &text, json());
    bench.bench().show_frequency();
    bench.bench().set_frequency_choice(of("level"));
    bench.bench().set_frequency_choice(of("message"));
    bench.wait_for_end();
    let top = must(some(bench.counted().top()).as_ref());
    assert_eq!(top.field(), "message");
}
