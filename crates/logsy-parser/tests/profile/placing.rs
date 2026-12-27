//! What a profile's timestamps need before they can be placed on the
//! timeline: a time zone, a year, or nothing.

use logsy_parser::{BuiltinProfile, ParserProfile, PlacingNeeds, ProfileLimits};

use crate::support::{valid, with_header};

fn needs_of(text: &str) -> Option<PlacingNeeds> {
    ParserProfile::placing_needs_of(text, &ProfileLimits::default())
}

const fn needs(time_zone: bool, year: bool) -> PlacingNeeds {
    PlacingNeeds { time_zone, year }
}

/// A profile whose timestamp is read in `format`, with `extra` in its
/// `[timestamp]` section.
fn timestamped(format: &str, extra: &str) -> String {
    with_header(&format!(
        "[timestamp]\npattern = '^(?<timestamp>\\S+)'\nformat = \"{format}\"\n{extra}"
    ))
}

#[test]
fn each_builtin_says_whether_it_needs_a_zone_and_the_text_says_the_same() {
    use BuiltinProfile as B;
    let expected = [
        (B::GenericText, needs(true, false)),
        (B::GenericTextUtc, needs(false, false)),
        (B::GenericIso8601, needs(false, false)),
        (B::JsonLines, needs(false, false)),
        (B::SerilogText, needs(false, false)),
        (B::Log4j, needs(true, false)),
        (B::IisW3c, needs(false, false)),
        (B::NginxAccess, needs(false, false)),
        (B::NginxError, needs(true, false)),
    ];
    assert_eq!(expected.len(), BuiltinProfile::ALL.len());
    for (builtin, expected) in expected {
        let loaded = valid(builtin.text()).placing_needs();
        assert_eq!(loaded, expected, "{builtin:?}");
        assert_eq!(needs_of(builtin.text()), Some(expected), "{builtin:?}");
    }
}

#[test]
fn an_offset_a_zone_in_the_profile_or_unix_seconds_need_no_zone() {
    let cases = [
        (timestamped("%Y-%m-%d %H:%M:%S", ""), needs(true, false)),
        (timestamped("%Y-%m-%d %H:%M:%S%z", ""), needs(false, false)),
        (
            timestamped("%Y-%m-%d %H:%M:%S", "timezone = \"Europe/Berlin\"\n"),
            needs(false, false),
        ),
        (timestamped("%s", ""), needs(false, false)),
        (timestamped("%s.%f", ""), needs(false, false)),
        (timestamped("%b %e %H:%M:%S", ""), needs(true, true)),
        (
            timestamped("%b %e %H:%M:%S", "timezone = \"UTC\"\n"),
            needs(false, true),
        ),
        (with_header(""), needs(false, false)),
    ];
    for (text, expected) in cases {
        assert_eq!(valid(&text).placing_needs(), expected, "{text}");
        assert_eq!(needs_of(&text), Some(expected), "{text}");
    }
}

#[test]
fn the_text_is_answered_without_compiling_its_patterns_but_not_when_unreadable() {
    let broken_pattern = timestamped("%Y-%m-%d %H:%M:%S", "").replace("\\S+", "(");
    assert_eq!(needs_of(&broken_pattern), Some(needs(true, false)));
    for unreadable in [
        "not a profile".to_owned(),
        timestamped("%Y-%m-%d", ""),
        timestamped("%Y-%m-%d %H:%M:%S", "timezone = \"Nowhere/Town\"\n"),
        timestamped("%Y-%m-%d %H:%M:%S", "timezone = \" \"\n"),
        with_header("[timestamp]\npattern = '^(?<timestamp>\\S+)'\n"),
    ] {
        assert_eq!(needs_of(&unreadable), None, "{unreadable}");
    }
}
