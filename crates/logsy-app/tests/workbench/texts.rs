//! The text of the results in a list.

use logsy_app::{ResultText, ResultTextLimit, SearchLimits, SearchStage};

use crate::support::{Bench, active, lines, must, regex, slowly, some, word};

fn texts(bench: &mut Bench, shown: std::ops::Range<u64>) -> Vec<ResultText> {
    bench.bench().read_results(shown.clone());
    bench.wait("texts", |bench| !active(bench).is_reading_texts());
    let search = bench.active();
    shown
        .map(|index| must(some(search.text(index)).clone()))
        .collect()
}

fn limited(bytes: usize) -> SearchLimits {
    SearchLimits {
        text: must(ResultTextLimit::new(bytes)),
        ..SearchLimits::default()
    }
}

#[test]
fn a_result_has_its_line_and_the_place_of_the_match() {
    let mut bench = Bench::showing("ä one hit\r\nhit two hit\r\n");
    bench.search("hit");
    let found = texts(&mut bench, 0..3);
    let places: Vec<_> = found
        .iter()
        .map(|text| (text.text.as_str(), text.matched.clone()))
        .collect();
    let expected = [
        ("ä one hit", 7..10),
        ("hit two hit", 0..3),
        ("hit two hit", 8..11),
    ];
    assert_eq!(places, expected);
    assert!(found.iter().all(|text| !text.cut_before && !text.cut_after));
}

#[test]
fn a_match_far_into_a_long_line_is_shown_with_what_is_around_it() {
    let line = format!("{}hit{}\n", "ä".repeat(500), "é".repeat(500));
    let mut bench = Bench::showing_with(limited(100), line);
    bench.search("hit");
    let text = &texts(&mut bench, 0..1)[0];
    assert!(text.cut_before && text.cut_after);
    assert_eq!(&text.text[text.matched.clone()], "hit");
    assert!(text.text.starts_with('ä') && text.text.ends_with('é'));
    assert!(text.text.len() <= 100);
    assert!(text.matched.start >= 20, "some text before it");
}

#[test]
fn a_match_at_the_limit_is_shown_whole() {
    let mut bench = Bench::showing_with(limited(64), format!("{}hit\n", "x".repeat(62)));
    bench.search("hit");
    let text = &texts(&mut bench, 0..1)[0];
    assert_eq!(&text.text[text.matched.clone()], "hit");
}

#[test]
fn a_match_longer_than_the_limit_is_shown_in_part() {
    let mut bench = Bench::showing_with(limited(64), format!("{}\n", "ab".repeat(100)));
    bench.start(regex("(ab)+"));
    bench.wait_for_end();
    let text = &texts(&mut bench, 0..1)[0];
    assert_eq!(text.matched, 0..64);
    assert!(!text.cut_before && text.cut_after);
}

#[test]
fn texts_in_view_are_kept_and_others_are_forgotten() {
    let mut bench = Bench::showing(lines(1_000, |_| true));
    bench.search("hit");
    texts(&mut bench, 0..10);
    assert!(bench.active().text(10).is_none(), "only what is asked for");
    texts(&mut bench, 8..18);
    assert!(bench.active().text(0).is_some(), "near enough");
    let last = texts(&mut bench, 900..910);
    assert_eq!(last[9].text, "line 910 hit");
    assert!(bench.active().text(8).is_none());
    // Beyond the last one there is nothing to read.
    bench.bench().read_results(995..1_010);
    bench.wait("texts", |bench| !active(bench).is_reading_texts());
    assert!(bench.active().text(999).is_some());
    assert!(bench.active().text(1_000).is_none());
    bench.bench().read_results(995..1_010);
    assert!(!bench.active().is_reading_texts(), "it is not asked again");
}

#[test]
fn texts_come_while_the_search_still_runs() {
    let mut bench = Bench::showing_with(slowly(), lines(400_000, |line| line < 100));
    bench.start(word("hit"));
    bench.wait("matches", |bench| active(bench).totals().found >= 99);
    assert_eq!(texts(&mut bench, 0..5)[4].text, "line 5 hit");
    assert_eq!(bench.active().stage(), &SearchStage::Running);
}
