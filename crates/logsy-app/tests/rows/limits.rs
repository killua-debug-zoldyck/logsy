use logsy_app::{MAX_ROW_CACHE_BYTES, MAX_ROW_CACHE_ROWS, MAX_ROW_TEXT_BYTES, RowLimits};

#[test]
fn each_limit_is_validated_and_named() {
    let default = RowLimits::default();
    let (text, bytes, rows) = (
        default.text_bytes(),
        default.cache_bytes(),
        default.cache_rows(),
    );
    assert!(RowLimits::new(text, bytes, rows).is_ok());
    assert!(RowLimits::new(1, bytes, rows).is_ok());
    assert!(RowLimits::new(MAX_ROW_TEXT_BYTES, MAX_ROW_CACHE_BYTES, MAX_ROW_CACHE_ROWS).is_ok());
    for (wrong, name) in [
        (RowLimits::new(0, bytes, rows), "bytes of a line"),
        (
            RowLimits::new(MAX_ROW_TEXT_BYTES + 1, bytes, rows),
            "bytes of a line",
        ),
        (RowLimits::new(text, 1_000, rows), "bytes of kept rows"),
        (
            RowLimits::new(text, MAX_ROW_CACHE_BYTES + 1, rows),
            "bytes of kept rows",
        ),
        (RowLimits::new(text, bytes, 10), "kept rows"),
        (
            RowLimits::new(text, bytes, MAX_ROW_CACHE_ROWS + 1),
            "kept rows",
        ),
    ] {
        let message = match wrong {
            Ok(limits) => panic!("{limits:?} was accepted"),
            Err(error) => error.to_string(),
        };
        assert!(message.contains(name), "{message}");
    }
}
