//! What is found, and when.

use logsy_app::{SearchInput, SearchStage, SearchTotals};
use logsy_model::ByteOffset;
use logsy_search::CaseSensitivity;

use crate::support::{Bench, active, lines, regex, slowly, some, word};

/// How many matches `input` has in `text`.
fn count(text: &str, input: SearchInput) -> u64 {
    let mut bench = Bench::showing(text);
    bench.start(input);
    bench.wait_for_end();
    assert!(matches!(bench.active().stage(), SearchStage::Complete(_)));
    bench.totals().found
}

#[test]
fn words_are_found_with_each_option() {
    let text = "Error error\nterror\nERROR_5 a.b axb\n";
    let ignoring_case = |text| SearchInput {
        case: CaseSensitivity::Insensitive,
        ..word(text)
    };
    let whole = |input| SearchInput {
        whole_word: true,
        ..input
    };
    assert_eq!(count(text, word("error")), 2);
    assert_eq!(count(text, ignoring_case("error")), 4);
    assert_eq!(count(text, whole(word("error"))), 1);
    assert_eq!(count(text, whole(ignoring_case("error"))), 2);
    assert_eq!(count(text, word("a.b")), 1, "a point is a point");
    assert_eq!(count(text, word("nowhere")), 0);
}

#[test]
fn regular_expressions_are_found_with_and_without_case() {
    let text = "Error error\nterror\nERROR_5 a.b axb\n";
    assert_eq!(count(text, regex("a.b")), 2);
    assert_eq!(count(text, regex(r"\berror\b")), 1);
    let ignoring_case = SearchInput {
        case: CaseSensitivity::Insensitive,
        ..regex("^error")
    };
    assert_eq!(count(text, ignoring_case), 2);
}

#[test]
fn utf_16_is_searched_and_the_match_is_selected() {
    let text = "\u{feff}one\r\nzwei 東京 drei\r\n";
    let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut bench = Bench::showing(bytes);
    bench.search("東京");
    assert_eq!(bench.totals().found, 1);
    // The mark, five characters of the first line and five of the second.
    assert_eq!(bench.selected(), Some((22, 26)));
}

#[test]
fn matches_are_there_while_the_search_runs() {
    let text = format!("a hit\n{}", lines(200_000, |_| false));
    let mut bench = Bench::showing_with(slowly(), text);
    bench.start(word("hit"));
    bench.wait("the first match", |bench| active(bench).totals().found > 0);
    bench.frame();
    assert_eq!(bench.active().stage(), &SearchStage::Running);
    let SearchTotals {
        searched_bytes,
        total_bytes,
        ..
    } = bench.totals();
    assert!(searched_bytes < total_bytes);
    assert_eq!(bench.selected(), Some((2, 5)), "the view is there already");
    bench.wait("progress", |bench| {
        active(bench).totals().searched_bytes > 100
    });
}

#[test]
fn a_stopped_search_keeps_what_it_found() {
    let text = format!("a hit\n{}", lines(400_000, |line| line == 400_000));
    let mut bench = Bench::showing_with(slowly(), text);
    bench.start(word("hit"));
    bench.wait("the first match", |bench| active(bench).totals().found > 0);
    bench.bench().stop_search();
    bench.wait_for_end();
    assert_eq!(bench.active().stage(), &SearchStage::Stopped);
    let totals = bench.totals();
    assert_eq!((totals.kept, totals.found), (1, 1));
    assert!(totals.searched_bytes < totals.total_bytes);
}

#[test]
fn a_new_search_takes_the_place_of_the_one_that_runs() {
    let text = lines(50_000, |line| line % 2 == 0);
    let mut bench = Bench::showing_with(slowly(), text);
    bench.start(word("hit"));
    bench.wait("matches", |bench| active(bench).totals().found > 1);
    bench.start(word("line 37777"));
    assert_eq!(bench.totals().found, 0, "nothing of the old one");
    bench.wait_for_end();
    assert_eq!(bench.active().input(), &word("line 37777"));
    assert_eq!(bench.totals().found, 1);
    assert_eq!(bench.current_line(), Some(37_777));
}

#[test]
fn a_pattern_that_is_not_valid_says_why() {
    let mut bench = Bench::showing("a hit\n");
    for (input, expected) in [
        (word(""), "empty"),
        (regex("a("), "unclosed group"),
        (regex(r"(\w{500}){500}"), "too large"),
        (regex(r"a\nb"), "line break"),
        (word("a\nb"), "line break"),
    ] {
        bench.start(input.clone());
        bench.wait_for_end();
        match bench.active().stage() {
            SearchStage::Failed(reason) => {
                assert!(reason.contains(expected), "{input:?}: {reason}");
            }
            other => panic!("{input:?}: {other:?}"),
        }
        assert_eq!(bench.totals().found, 0);
        assert_eq!(bench.selected(), None, "the view stays");
    }
    bench.search("hit");
    assert_eq!(bench.totals().found, 1, "the next one works");
}

#[test]
fn rows_are_read_while_a_search_runs() {
    let mut bench = Bench::showing_with(slowly(), lines(400_000, |_| false));
    bench.start(word("nowhere"));
    for line in [300_001, 5, 200_000] {
        let offset = lines(line - 1, |_| false).len() as u64;
        let mut view = some(bench.bench().view());
        view.rows.to_offset(ByteOffset::new(offset));
        view.moved(false);
        assert_eq!(bench.top_line(), Some(line as u64));
    }
    assert_eq!(bench.active().stage(), &SearchStage::Running);
}

#[test]
fn an_empty_window_searches_nothing() {
    let mut bench = Bench::with(slowly());
    bench.start(word("hit"));
    bench.frame();
    assert!(bench.bench().active_search().is_none());
}

#[test]
fn an_ended_search_leaves_nothing_behind() {
    let mut bench = Bench::showing("a hit\n");
    bench.search("hit");
    bench.bench().end_search();
    bench.frame();
    assert!(bench.bench().active_search().is_none());
    assert!(some(bench.bench().view()).search.is_none());
}
