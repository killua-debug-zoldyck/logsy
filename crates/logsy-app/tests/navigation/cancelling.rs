use logsy_app::{LineTarget, OffsetTarget, go_to_line, go_to_offset, select_lines};
use logsy_index::LineScanner;
use logsy_model::{ByteOffset, CancellationToken};

use crate::support::{Opened, must, scanner};

fn cancelled() -> LineScanner {
    let token = CancellationToken::new();
    token.cancel();
    scanner().cancelled_by(token)
}

#[test]
fn a_cancelled_scan_is_an_answer_not_an_error() {
    let log = Opened::new(b"one\ntwo\nthree\nfour\n");
    let source = log.source();
    let line = must(go_to_line(&source, &mut cancelled(), 4));
    assert_eq!(line, LineTarget::Cancelled);
    let offset = must(go_to_offset(&source, &mut cancelled(), ByteOffset::new(6)));
    assert_eq!(offset, OffsetTarget::Cancelled);
    let selected = select_lines(&source, &mut cancelled(), &log.at(1), &log.at(3));
    assert_eq!(must(selected), None);
}

#[test]
fn a_token_that_is_not_cancelled_changes_nothing() {
    let log = Opened::new(b"one\ntwo\nthree\nfour\n");
    let mut scanner = scanner().cancelled_by(CancellationToken::new());
    let found = must(go_to_line(&log.source(), &mut scanner, 4));
    assert_eq!(found, LineTarget::At(log.at(4)));
}
