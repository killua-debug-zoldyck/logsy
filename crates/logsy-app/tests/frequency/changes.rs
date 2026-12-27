//! A source that changes after the count: the numbers stay those of the
//! count, and the change is said.

use std::fs;

use logsy_app::Freshness;

use crate::support::{Bench, forty_minutes_for, must, some, text_in_utc, text_line};

#[test]
fn a_grown_source_is_said_and_the_numbers_stay() {
    let mut bench = Bench::new();
    let a = bench.log("a.log", &text_line(1, "INFO", "x"), text_in_utc());
    bench.count_with(forty_minutes_for(None));
    bench.append("a.log", &text_line(2, "INFO", "later"));
    bench.wait("the growth", |bench| {
        bench
            .frequency()
            .is_some_and(|frequency| frequency.freshness(a) == Freshness::Grown)
    });
    assert_eq!(some(bench.counted().values(0..1)).total, 1);
}

#[test]
fn a_replaced_or_truncated_source_is_said_stale() {
    let mut bench = Bench::new();
    let text = text_line(1, "INFO", "x").repeat(5);
    let a = bench.log("a.log", &text, text_in_utc());
    bench.count_with(forty_minutes_for(None));
    // Shorter: truncated, then written again.
    must(fs::write(
        bench.folder.join("a.log"),
        text_line(1, "INFO", "y"),
    ));
    bench.wait("the replacement", |bench| {
        bench
            .frequency()
            .is_some_and(|frequency| frequency.freshness(a) == Freshness::Replaced)
    });
    assert_eq!(some(bench.counted().values(0..1)).total, 5);
}

#[test]
fn a_closed_source_is_said() {
    let mut bench = Bench::new();
    let a = bench.log("a.log", &text_line(1, "INFO", "x"), text_in_utc());
    bench.count_with(forty_minutes_for(None));
    let tab = bench.bench().session().tabs()[0].id();
    bench.bench().session_mut().close(tab);
    bench.wait("the close", |bench| {
        bench
            .frequency()
            .is_some_and(|frequency| frequency.freshness(a) == Freshness::Closed)
    });
    assert_eq!(some(bench.counted().values(0..1)).total, 1);
}
