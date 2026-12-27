//! A scan stops at its next read once its token is cancelled.

use logsy_index::{IndexError, LineLookup};
use logsy_model::{ByteOffset, CancellationToken};

use crate::support::{TempDir, index_all, interval, must, reader, scanner};

#[test]
fn a_cancelled_scanner_stops_every_kind_of_scan() {
    let dir = TempDir::new("cancelled-scan");
    let path = dir.file("app.log", b"one\ntwo\nthree\nfour\n");
    let reader = reader(&path);
    let index = index_all(&reader, interval(100));
    let token = CancellationToken::new();
    let mut scanner = scanner().cancelled_by(token.clone());
    let lookup = LineLookup::new(&index, &reader);

    let found = must(lookup.line_start(&mut scanner, 4), "before cancelling");
    assert_eq!(found, Some(ByteOffset::new(14)));

    token.cancel();
    let offset = ByteOffset::new(10);
    let encoding = index.encoding();
    let results = [
        lookup.line_start(&mut scanner, 4).map(|_| ()),
        lookup.line_number_at(&mut scanner, offset).map(|_| ()),
        scanner
            .line_start_containing(&reader, encoding, offset, 100)
            .map(|_| ()),
        scanner
            .next_line_start(&reader, encoding, offset, 100)
            .map(|_| ()),
    ];
    for result in results {
        assert!(matches!(result, Err(IndexError::Cancelled)), "{result:?}");
    }
}
