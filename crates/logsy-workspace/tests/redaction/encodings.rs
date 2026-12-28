use crate::support::{Source, contains, literal, must, record, regex, rules};

fn utf16(text: &str, big_endian: bool) -> Vec<u8> {
    text.encode_utf16()
        .flat_map(|unit| {
            if big_endian {
                unit.to_be_bytes()
            } else {
                unit.to_le_bytes()
            }
        })
        .collect()
}

#[test]
fn a_utf_16_source_stays_utf_16_with_the_replacement_in_its_encoding() {
    for big_endian in [false, true] {
        let text = "user=Zoë 🔑 ok\r\nuser=Zoë again\r\n";
        let mut bytes = utf16("\u{feff}", big_endian);
        bytes.extend(utf16(text, big_endian));
        let source = Source::new(&bytes);
        let rules = rules(vec![literal("Zoë", "[名]"), regex("🔑", "key")]);
        let end = bytes.len() - 4;

        must(source.export(&[record(2, end, 1, 2)], &rules));

        assert_eq!(
            source.exported("records.redacted"),
            utf16("user=[名] key ok\r\nuser=[名] again", big_endian)
        );
        assert!(!contains(
            &source.exported("records.redacted"),
            &utf16("Zoë", big_endian)
        ));
        // Spans are bytes of the source: 2 for the mark, 10 for "user=".
        let manifest = source.manifest();
        assert!(
            manifest.contains("\"line\":1,\"span\":{\"start\":12,\"end\":18}"),
            "{manifest}"
        );
    }
}

#[test]
fn records_of_a_utf_16_source_are_ended_by_a_utf_16_line_feed() {
    for big_endian in [false, true] {
        let mut bytes = utf16("\u{feff}", big_endian);
        bytes.extend(utf16("user=Zoë 🔑 ok\r\nuser=Zoë again\r\n", big_endian));
        let source = Source::new(&bytes);
        let rules = rules(vec![literal("Zoë", "[名]")]);
        // The mark, then 14 code units, then the line break.
        let (first_end, second_start) = (2 + 28, 2 + 28 + 4);

        must(source.export(
            &[
                record(2, first_end, 1, 1),
                record(second_start, bytes.len() - 4, 2, 1),
            ],
            &rules,
        ));

        assert_eq!(
            source.exported("records.redacted"),
            utf16("user=[名] 🔑 ok\nuser=[名] again", big_endian)
        );
    }
}

#[test]
fn bytes_that_are_not_text_are_copied_exactly_around_a_redaction() {
    let source = Source::new(b"\xff\xfe\x00 pin=1234 \xc3(\xff\nrest\n");
    let end = 18;
    must(source.export(
        &[record(0, end, 1, 1)],
        &rules(vec![regex("pin=\\d+", "pin=*")]),
    ));
    // Starts like a UTF-16 byte order mark, so it is read as UTF-16, where
    // the pattern does not occur; as UTF-8 it does.
    let utf8 = Source::new(b"x\xff\xfe\x00 pin=1234 \xc3(\xff\nrest\n");
    must(utf8.export(
        &[record(0, 17, 1, 1)],
        &rules(vec![regex("pin=\\d+", "pin=*")]),
    ));
    assert_eq!(
        utf8.exported("records.redacted"),
        b"x\xff\xfe\x00 pin=* \xc3(\xff"
    );
}
