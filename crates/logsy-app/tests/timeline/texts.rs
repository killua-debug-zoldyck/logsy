//! The texts of the rows in view: read by a task, bounded, and said when they
//! cannot be read.

use std::fs;

use logsy_app::{Freshness, LineStart};

use crate::support::{Bench, must, some, text_in_utc, text_line};

fn read(bench: &mut Bench, shown: std::ops::Range<usize>) {
    bench.bench().read_timeline(shown);
    bench.wait("the texts", |bench| {
        !some(bench.timeline()).is_reading_texts()
    });
}

fn text(bench: &mut Bench, index: usize) -> Option<Result<LineStart, String>> {
    bench.active().text(index).cloned()
}

fn read_text(bench: &mut Bench, index: usize) -> LineStart {
    must(some(text(bench, index)))
}

#[test]
fn texts_are_read_for_the_rows_asked_and_are_bounded() {
    let mut bench = Bench::new();
    let long = "x".repeat(5000);
    let hostile = "\u{1b}[31m\u{0}\u{202e}end";
    let mut bytes = format!(
        "{}{}  at trace\r\n{}",
        text_line(0, "INFO", &long),
        text_line(1, "ERROR", hostile).replace('\n', "\r\n"),
        text_line(2, "INFO", "bad ")
    )
    .into_bytes();
    bytes.pop();
    bytes.extend([0xff, b'\n']);
    bytes.extend(text_line(3, "INFO", "not asked for").into_bytes());
    let path = bench.write("app.log", "");
    must(fs::write(&path, &bytes));
    must(bench.bench().session_mut().open(&path));
    bench.settle();
    let source = bench.bench().session().sources()[0].id();
    must(bench.bench().set_reading(source, text_in_utc()));
    bench.build();
    assert_eq!(text(&mut bench, 0), None, "nothing is read unasked");
    read(&mut bench, 0..3);

    let first = read_text(&mut bench, 0);
    assert!(first.is_cut_off);
    assert_eq!(first.text.len(), 1024, "the default limit");
    let second = read_text(&mut bench, 1);
    assert!(second.text.ends_with(hostile), "{:?}", second.text);
    assert!(!second.is_cut_off, "only the first line");
    assert!(read_text(&mut bench, 2).text.ends_with("bad \u{fffd}"));
    assert_eq!(text(&mut bench, 3), None);

    read(&mut bench, 3..50);
    assert!(read_text(&mut bench, 3).text.ends_with("not asked for"));
    assert_eq!(text(&mut bench, 0), None, "only rows in view are kept");
}

fn built(lines: u32) -> Bench {
    let mut bench = Bench::new();
    let text: String = (0..lines).map(|at| text_line(at, "INFO", "row")).collect();
    bench.log("app.log", &text, text_in_utc());
    bench.build();
    bench
}

#[test]
fn a_row_that_cannot_be_read_says_so() {
    let mut bench = built(2);
    // Windows refuses to read a part that another handle holds locked.
    let holder = must(fs::File::open(bench.folder.join("app.log")));
    must(holder.lock());
    read(&mut bench, 0..2);
    let failed = some(text(&mut bench, 1));
    assert!(failed.is_err(), "{failed:?}");
    must(holder.unlock());
}

#[test]
fn a_row_whose_bytes_are_gone_is_not_shown_as_an_empty_line() {
    let mut bench = built(3);
    // Truncated, and asked for before anybody noticed.
    bench.write("app.log", "");
    read(&mut bench, 0..3);
    let gone = some(text(&mut bench, 2));
    assert!(
        gone.as_ref().is_err_and(|why| why.contains("shorter")),
        "{gone:?}"
    );
}

#[test]
fn rows_of_a_replaced_file_are_not_read() {
    let mut bench = built(3);
    let source = bench.bench().session().sources()[0].id();
    bench.write("app.log", "x\n");
    bench.wait("the truncation", |bench| {
        some(bench.timeline()).freshness(source) == Freshness::Replaced
    });
    read(&mut bench, 0..3);
    assert_eq!(text(&mut bench, 0), None);
}

#[test]
fn building_again_drops_the_texts() {
    let mut bench = built(2);
    read(&mut bench, 0..2);
    assert!(text(&mut bench, 0).is_some());
    bench.bench().build_timeline_now();
    bench.wait_for_end();
    assert_eq!(text(&mut bench, 0), None);
    assert!(!bench.active().is_reading_texts());
}
