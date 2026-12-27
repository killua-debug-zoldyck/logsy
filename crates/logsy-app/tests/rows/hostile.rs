use logsy_app::{RowEnd, RowLimits, RowSlot};
use logsy_index::IndexError;
use logsy_model::{ByteOffset, CancellationToken};

use crate::support::{Viewer, lines, must};

fn text_limit(bytes: usize) -> RowLimits {
    let default = RowLimits::default();
    must(RowLimits::new(
        bytes,
        default.cache_bytes(),
        default.cache_rows(),
    ))
}

/// The rows of the window as (text, cut off).
fn rows(viewer: &Viewer) -> Vec<(String, bool)> {
    viewer
        .view
        .window()
        .iter()
        .map(|slot| match slot {
            RowSlot::Read { row, .. } => (row.text().to_owned(), row.is_cut_off()),
            RowSlot::Waiting => panic!("a row is missing"),
        })
        .collect()
}

#[test]
fn a_long_line_is_cut_off_at_a_character_and_says_so() {
    for ending in ["\n", "\r\n"] {
        // The limit of 8 bytes falls into the last character.
        let text = format!("12345678{ending}123456789{ending}123456ä9{ending}1234567ä{ending}");
        let mut viewer = Viewer::with_limits(text.as_bytes(), text_limit(8));
        viewer.settle();
        let expected = [
            ("12345678", false),
            ("12345678", true),
            ("123456ä", true),
            ("1234567", true),
        ];
        assert_eq!(
            rows(&viewer),
            expected.map(|(text, cut)| (text.to_owned(), cut)),
            "{ending:?}"
        );
    }
}

#[test]
fn a_terminator_that_the_limit_splits_is_still_a_terminator() {
    let mut viewer = Viewer::with_limits(b"1234567\r\nnext\n", text_limit(8));
    viewer.settle();
    assert_eq!(
        rows(&viewer),
        [("1234567".to_owned(), false), ("next".to_owned(), false)]
    );
}

#[test]
fn rows_behind_a_giant_line_come_before_their_numbers_and_then_fill_the_window() {
    // The last checkpoint is line 17, before the giant line.
    let mut contents = lines(18);
    contents.extend(std::iter::repeat_n(b'x', 5 * 1024 * 1024));
    contents.extend(b"\na\nb\nc\n");
    let mut viewer = Viewer::indexed(&contents);
    viewer
        .view
        .to_offset(ByteOffset::new(contents.len() as u64 - 2));
    let Some(request) = viewer.view.next_request() else {
        panic!("a jump needs rows");
    };
    let answers = must(viewer.run(&request));
    assert!(answers.len() > 1, "a part comes first");
    viewer.view.accept(answers[0].clone());
    assert_eq!(viewer.shown(), ["? c"]);
    for answer in answers {
        viewer.view.accept(answer);
    }
    viewer.view.finished(&request, false);
    viewer.settle();
    assert_eq!(viewer.shown()[0], "13 line 13");
    assert_eq!(viewer.shown()[9], "22 c");
}

#[test]
fn a_task_that_brings_nothing_is_not_asked_again_until_something_changes() {
    let mut viewer = Viewer::new(&lines(100));
    let Some(request) = viewer.view.next_request() else {
        panic!("a new view needs rows");
    };
    assert_eq!(viewer.view.next_request(), None, "a task works on it");
    viewer.view.finished(&request, false);
    assert_eq!(
        viewer.view.next_request(),
        None,
        "it would end the same way"
    );
    viewer.view.source_grew(5_000, 0);
    assert_eq!(viewer.view.next_request(), Some(request));
}

#[test]
fn invalid_bytes_are_shown_and_map_to_themselves() {
    let mut viewer = Viewer::new(b"a\xFF\xFEb\x00c\n\xE2\x82\n");
    viewer.settle();
    assert_eq!(
        rows(&viewer),
        [
            ("a\u{fffd}\u{fffd}b\0c".to_owned(), false),
            ("\u{fffd}".to_owned(), false)
        ]
    );
    let Some(row) = viewer.view.row(ByteOffset::new(0)) else {
        panic!("the row is there");
    };
    let after_both = "a\u{fffd}\u{fffd}".len();
    assert_eq!(row.source_offset(after_both), Some(ByteOffset::new(3)));
}

#[test]
fn an_odd_last_byte_of_utf_16_is_one_replaced_character() {
    let mut viewer = Viewer::new(b"\xFF\xFEa\0\n\0b");
    viewer.settle();
    assert_eq!(viewer.shown(), ["1 a", "2 \u{fffd}"]);
}

/// A line of 3 MiB between short ones.
fn with_a_giant_line() -> Vec<u8> {
    let mut contents = lines(30);
    contents.extend(std::iter::repeat_n(b'x', 3 * 1024 * 1024));
    contents.push(b'\n');
    contents.extend(lines(30));
    contents
}

#[test]
fn what_is_before_a_giant_line_is_shown_without_waiting_for_its_end() {
    let contents = with_a_giant_line();
    let mut viewer = Viewer::new(&contents);
    let of_28 = crate::support::start_of(&contents, 28);
    viewer.view.to_offset(ByteOffset::new(of_28));
    let Some(request) = viewer.view.next_request() else {
        panic!("a jump needs rows");
    };
    let answers = must(viewer.run(&request));
    assert!(answers.len() > 1, "a part comes first");
    viewer.view.accept(answers[0].clone());
    let window = viewer.view.window();
    let giant = match window[3] {
        RowSlot::Read { row, .. } => row,
        RowSlot::Waiting => panic!("the giant line itself is there"),
    };
    assert_eq!(giant.end(), RowEnd::Unknown);
    assert!(giant.is_cut_off());
    assert_eq!(window[4], RowSlot::Waiting);

    for answer in answers {
        viewer.view.accept(answer);
    }
    viewer.view.finished(&request, false);
    viewer.settle();
    assert_eq!(viewer.shown()[4], "? line 1");
}

#[test]
fn a_giant_line_can_be_passed_in_both_directions() {
    let contents = with_a_giant_line();
    let mut viewer = Viewer::new(&contents);
    viewer.view.to_end();
    viewer.settle();
    assert_eq!(viewer.shown()[9], "? line 30");
    viewer.view.scroll_rows(-25);
    viewer.settle();
    assert_eq!(viewer.shown()[0], "? line 27");
    assert!(viewer.shown()[4].starts_with("? xxx"));
    assert_eq!(viewer.shown()[5], "? line 1");
    viewer.view.to_start();
    viewer.settle();
    viewer.view.scroll_rows(31);
    viewer.settle();
    assert_eq!(viewer.shown()[0], "32 line 1");
}

#[test]
fn a_cancelled_task_gives_no_answer() {
    let viewer = Viewer::new(&lines(10));
    let mut view = logsy_app::RowView::new(
        crate::support::FIRST,
        viewer.encoding,
        50,
        RowLimits::default(),
    );
    view.resize(10);
    let Some(request) = view.next_request() else {
        panic!("a new view needs rows");
    };
    let source = logsy_app::IndexedSource {
        source: logsy_model::SourceId::from_raw(1),
        generation: crate::support::FIRST,
        index: &viewer.index,
        reader: &viewer.reader,
    };
    let cancel = CancellationToken::new();
    cancel.cancel();
    let answer = must(logsy_app::read_rows(&source, &request, &cancel, |_| {}));
    assert_eq!(answer, None);
}

#[test]
fn a_source_that_shrank_fails_once_and_not_in_every_frame() {
    let mut viewer = Viewer::indexed(&lines(1_000));
    viewer.settle();
    let file = must(std::fs::OpenOptions::new().write(true).open(&viewer.path));
    must(file.set_len(100));
    viewer.view.to_offset(ByteOffset::new(5_000));
    let Some(request) = viewer.view.next_request() else {
        panic!("a jump needs rows");
    };
    // The index knows more bytes than there are.
    let failed = matches!(viewer.run(&request), Err(IndexError::SourceChanged { .. }));
    viewer.view.finished(&request, true);
    assert!(failed || viewer.view.next_request().is_none());
    assert_eq!(viewer.shown()[0], "1 line 1", "the window stays");
}
