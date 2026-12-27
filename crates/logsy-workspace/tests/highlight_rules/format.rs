use logsy_workspace::HighlightStyle;

use crate::support::{example, literal, must, parse, regex, rules};

#[test]
fn rules_are_written_in_order_with_every_option_spelled_out() {
    assert_eq!(
        example().to_text(),
        r#"schema_version = 1
name = "Payments"

[[rule]]
literal = "timeout"
ignore_case = true
whole_word = true
style = "critical"

[[rule]]
regex = "took \\d{4,}ms"
ignore_case = false
style = "important"
"#
    );
}

#[test]
fn what_is_written_reads_back_the_same() {
    let every_style = HighlightStyle::ALL
        .into_iter()
        .map(|style| literal(style.name(), style))
        .collect();
    for original in [
        example(),
        rules("styles", every_style),
        rules("odd", vec![regex("\"\\\\é\u{7}", HighlightStyle::Muted)]),
    ] {
        let read = must(parse(&original.to_text()));
        assert_eq!(read.name(), original.name());
        assert_eq!(read.rules(), original.rules());
    }
}

#[test]
fn a_hand_written_file_may_leave_out_pattern_options() {
    let text = "schema_version = 1\r\nname = 'mine'\r\n[[rule]]\r\nregex = '^FATAL'\r\n\
                style = 'critical'\r\n";
    let read = must(parse(text));
    assert_eq!(read.rules(), [regex("^FATAL", HighlightStyle::Critical)]);
}
