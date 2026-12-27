use logsy_search::{CaseSensitivity, LiteralPattern, Matcher, Query, RegexLimits, RegexPattern};

use crate::support::{every_option, literal, must, parse, profile, regex};

#[test]
fn a_profile_is_written_as_readable_text_with_every_option_spelled_out() {
    assert_eq!(
        every_option().to_text(),
        r#"schema_version = 1
name = "Slow payments"

[[include]]
literal = "exact"
ignore_case = false
whole_word = false

[[include]]
literal = "Any Case"
ignore_case = true
whole_word = true

[[include]]
regex = "took \\d{4,}ms"
ignore_case = false

[[include]]
regex = "^fatal"
ignore_case = true

[[exclude]]
literal = "heartbeat"
ignore_case = false
whole_word = false
"#
    );
}

#[test]
fn what_is_written_reads_back_the_same() {
    let original = every_option();
    let read = must(parse(&original.to_text()));
    assert_eq!(read.name(), original.name());
    assert_eq!(read.include(), original.include());
    assert_eq!(read.exclude(), original.exclude());
}

#[test]
fn any_text_survives() {
    for text in [
        "quote \" and ''' and \\ backslash\\",
        "tab\tbell\u{7}escape\u{1b}delete\u{7f}nul\0",
        "Zürich 東京 🔍 \u{2028}\u{feff}",
        "# not a comment = [x]",
        " spaces ",
    ] {
        let original = profile("odd", vec![literal(text)], Vec::new());
        let read = must(parse(&original.to_text()));
        assert_eq!(read.include(), [literal(text)], "{text:?}");
    }
}

#[test]
fn a_hand_written_file_may_leave_out_options() {
    // Windows line endings, as an editor or a checkout may give them.
    let text = "# for incident reviews\r\nschema_version = 1\r\nname = \"Hand\"\r\n\
                [[include]]\r\nregex = '\\d+ms'\r\n[[include]]\r\nliteral = 'slow'\r\n";
    let read = must(parse(text));
    assert_eq!(read.include(), [regex(r"\d+ms"), literal("slow")]);
    assert!(read.exclude().is_empty());
}

#[test]
fn an_imported_profile_finds_what_the_live_query_finds() {
    let limits = RegexLimits::default();
    let live = must(Query::new(
        vec![
            must(Matcher::literal(&LiteralPattern {
                text: "exact".to_owned(),
                ..LiteralPattern::default()
            })),
            must(Matcher::literal(&LiteralPattern {
                text: "Any Case".to_owned(),
                case: CaseSensitivity::Insensitive,
                whole_word: true,
            })),
            must(Matcher::regex(
                &RegexPattern {
                    pattern: r"took \d{4,}ms".to_owned(),
                    ..RegexPattern::default()
                },
                &limits,
            )),
            must(Matcher::regex(
                &RegexPattern {
                    pattern: "^fatal".to_owned(),
                    case: CaseSensitivity::Insensitive,
                },
                &limits,
            )),
        ],
        vec![must(Matcher::literal(&LiteralPattern {
            text: "heartbeat".to_owned(),
            ..LiteralPattern::default()
        }))],
    ));
    let imported = must(parse(&every_option().to_text()));

    let mut results = Vec::new();
    for line in [
        "an exact match",
        "an Exact match",
        "ANY CASE at all",
        "any cases at all",
        "took 1234ms",
        "took 123ms",
        "FATAL: disk",
        "not FATAL: disk",
        "exact heartbeat",
        "exact Heartbeat",
        "nothing",
    ] {
        let found = imported.query().is_match(line);
        assert_eq!(found, live.is_match(line), "{line}");
        results.push(found);
    }
    assert_eq!(
        results,
        [
            true, false, true, false, true, false, true, false, false, true, false
        ]
    );
}
