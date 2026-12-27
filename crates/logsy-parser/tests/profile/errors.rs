//! Invalid profiles are rejected with an actionable, located error.

use logsy_parser::{FormatError, ParserProfile, ProfileErrorKind, ProfileLimits};
use logsy_search::{PatternError, RegexLimits};

use crate::support::{fixture, invalid, with_header};

#[test]
fn a_toml_syntax_error_is_reported_with_its_line() {
    let error = invalid("schema_version = 1\nname = \n");

    assert!(matches!(error.kind(), ProfileErrorKind::Syntax { .. }));
    assert_eq!(error.location().map(|at| at.line), Some(2));
}

#[test]
fn a_profile_larger_than_the_limit_is_rejected_before_parsing() {
    let limits = ProfileLimits::new(64, 8, RegexLimits::default()).expect("valid limits");
    let text = with_header(&format!("# {}\n", "x".repeat(100)));

    let error = ParserProfile::parse(&text, &limits).expect_err("too large");

    assert_eq!(
        error.kind(),
        &ProfileErrorKind::TooLarge {
            len: text.len(),
            max: 64
        }
    );
}

#[test]
fn the_schema_version_is_required_and_checked() {
    let missing = invalid("name = \"No version\"\n");
    assert_eq!(missing.kind(), &ProfileErrorKind::MissingKey);
    assert_eq!(missing.key(), "schema_version");

    let newer = invalid("schema_version = 2\nname = \"Future\"\n");
    assert_eq!(
        newer.kind(),
        &ProfileErrorKind::UnsupportedSchemaVersion {
            found: 2,
            supported: 1
        }
    );
    assert!(newer.to_string().contains("newer"), "{newer}");

    let text = invalid("schema_version = \"1\"\nname = \"Quoted\"\n");
    assert_eq!(
        text.kind(),
        &ProfileErrorKind::WrongType {
            expected: "integer",
            found: "string"
        }
    );
    assert_eq!(text.location().map(|at| at.line), Some(1));
}

#[test]
fn an_unknown_key_is_named_with_the_keys_allowed_there() {
    let error = invalid(&fixture("invalid-unknown-key.toml"));

    assert!(matches!(error.kind(), ProfileErrorKind::UnknownKey { .. }));
    assert_eq!(error.key(), "timestamp.fromat");
    let at = error.location().expect("located");
    assert_eq!((at.line, at.column), (7, 1));
    let message = error.to_string();
    assert!(message.contains("line 7"), "{message}");
    assert!(message.contains("pattern, format, timezone"), "{message}");

    let top = invalid(&with_header("colour = \"red\"\n"));
    assert_eq!(top.key(), "colour");
}

#[test]
fn the_name_must_not_be_empty() {
    let error = invalid("schema_version = 1\nname = \"  \"\n");

    assert_eq!(error.key(), "name");
    assert!(matches!(
        error.kind(),
        ProfileErrorKind::InvalidValue { .. }
    ));
}

#[test]
fn an_invalid_regex_carries_the_compiler_explanation() {
    let error = invalid(&with_header(
        "[timestamp]\npattern = '(?<timestamp>[0-9'\nformat = '%s'\n",
    ));

    assert_eq!(error.key(), "timestamp.pattern");
    assert!(matches!(
        error.kind(),
        ProfileErrorKind::Pattern(PatternError::InvalidRegex { .. })
    ));
    assert_eq!(error.location().map(|at| at.line), Some(4));
}

#[test]
fn a_pattern_without_its_named_capture_is_rejected() {
    let error = invalid(&with_header(
        "[severity]\npattern = '(?<level>ERROR|WARN)'\n",
    ));

    assert_eq!(error.key(), "severity.pattern");
    assert_eq!(
        error.kind(),
        &ProfileErrorKind::MissingCapture {
            group: "severity".to_owned()
        }
    );
    assert!(error.to_string().contains("(?<severity>"), "{error}");
}

#[test]
fn a_pattern_that_needs_a_line_break_is_rejected() {
    let error = invalid(&with_header(
        "[[fields]]\nname = \"pair\"\npattern = '(?<pair>a\\nb)'\n",
    ));

    assert_eq!(error.key(), "fields[0].pattern");
    assert_eq!(
        error.kind(),
        &ProfileErrorKind::Pattern(PatternError::ContainsLineTerminator)
    );
}

#[test]
fn a_regex_above_the_size_limit_is_rejected() {
    let small = RegexLimits::new(1024, 1024).expect("valid regex limits");
    let limits = ProfileLimits::new(4096, 8, small).expect("valid limits");
    let text = with_header("[severity]\npattern = '(?<severity>\\w{50})'\n");

    let error = ParserProfile::parse(&text, &limits).expect_err("too big");

    assert_eq!(
        error.kind(),
        &ProfileErrorKind::Pattern(PatternError::RegexTooBig { limit: 1024 })
    );
}

#[test]
fn an_invalid_timestamp_format_is_rejected() {
    let error = invalid(&with_header(
        "[timestamp]\npattern = '(?<timestamp>\\S+)'\nformat = '%Y-%m-%d'\n",
    ));

    assert_eq!(error.key(), "timestamp.format");
    assert_eq!(
        error.kind(),
        &ProfileErrorKind::Format(FormatError::MissingComponent {
            component: "hour (%H)"
        })
    );
}

#[test]
fn the_timestamp_needs_pattern_and_format_and_a_non_empty_timezone() {
    let no_format = invalid(&with_header(
        "[timestamp]\npattern = '(?<timestamp>\\S+)'\n",
    ));
    assert_eq!(no_format.key(), "timestamp.format");
    assert_eq!(no_format.kind(), &ProfileErrorKind::MissingKey);

    let empty_zone = invalid(&with_header(
        "[timestamp]\npattern = '(?<timestamp>\\S+)'\nformat = '%s'\ntimezone = ''\n",
    ));
    assert_eq!(empty_zone.key(), "timestamp.timezone");
    assert!(matches!(
        empty_zone.kind(),
        ProfileErrorKind::InvalidValue { .. }
    ));
}

#[test]
fn unknown_choices_list_what_is_allowed() {
    let field_type = invalid(&with_header(
        "[[fields]]\nname = \"n\"\npattern = '(?<n>\\d+)'\ntype = \"number\"\n",
    ));
    assert_eq!(field_type.key(), "fields[0].type");
    assert!(matches!(
        field_type.kind(),
        ProfileErrorKind::UnknownChoice { .. }
    ));
    assert!(
        field_type.to_string().contains("string, integer, float"),
        "{field_type}"
    );

    let unit = invalid(&with_header(
        "[[fields]]\nname = \"n\"\npattern = '(?<n>\\d+)'\ntype = \"integer\"\nunit = \"parsecs\"\n",
    ));
    assert_eq!(unit.key(), "fields[0].unit");
    assert!(unit.to_string().contains("ms"), "{unit}");

    let strategy = invalid(&with_header("[multiline]\nstrategy = \"regex\"\n"));
    assert_eq!(strategy.key(), "multiline.strategy");
    assert!(
        strategy
            .to_string()
            .contains("every_line, timestamp_boundary"),
        "{strategy}"
    );
}

#[test]
fn a_unit_needs_a_numeric_field() {
    let error = invalid(&with_header(
        "[[fields]]\nname = \"user\"\npattern = '(?<user>\\w+)'\nunit = \"ms\"\n",
    ));

    assert_eq!(error.key(), "fields[0].unit");
    assert_eq!(error.kind(), &ProfileErrorKind::UnitOnText);
}

#[test]
fn field_names_are_checked() {
    let bad = invalid(&with_header(
        "[[fields]]\nname = \"Bad-Name\"\npattern = '(?<x>\\w+)'\n",
    ));
    assert_eq!(bad.key(), "fields[0].name");
    assert!(matches!(
        bad.kind(),
        ProfileErrorKind::InvalidFieldName { .. }
    ));

    let reserved = invalid(&with_header(
        "[[fields]]\nname = \"severity\"\npattern = '(?<severity>\\w+)'\n",
    ));
    assert_eq!(
        reserved.kind(),
        &ProfileErrorKind::ReservedFieldName {
            name: "severity".to_owned()
        }
    );

    let duplicate = invalid(&with_header(
        "[[fields]]\nname = \"a\"\npattern = '(?<a>\\w+)'\n\
         [[fields]]\nname = \"a\"\npattern = '(?<a>\\d+)'\n",
    ));
    assert_eq!(duplicate.key(), "fields[1].name");
    assert_eq!(
        duplicate.kind(),
        &ProfileErrorKind::DuplicateField {
            name: "a".to_owned()
        }
    );
}

#[test]
fn the_number_of_fields_is_limited() {
    let limits = ProfileLimits::new(4096, 2, RegexLimits::default()).expect("valid limits");
    let field = "[[fields]]\nname = \"f{}\"\npattern = '(?<f{}>\\d)'\n";
    let body: String = (0..3)
        .map(|index| field.replace("{}", &index.to_string()))
        .collect();

    let error = ParserProfile::parse(&with_header(&body), &limits).expect_err("too many");

    assert_eq!(error.key(), "fields");
    assert_eq!(
        error.kind(),
        &ProfileErrorKind::TooManyFields { count: 3, max: 2 }
    );
    let message = error.to_string();
    assert!(
        message.contains("remove fields"),
        "says what to do: {message}"
    );
    assert!(
        !message.contains("raise"),
        "advises no setting the window lacks: {message}"
    );
}

#[test]
fn timestamp_boundaries_need_a_timestamp_rule() {
    let error = invalid(&with_header(
        "[multiline]\nstrategy = \"timestamp_boundary\"\n",
    ));

    assert_eq!(error.key(), "multiline.strategy");
    assert_eq!(error.kind(), &ProfileErrorKind::BoundaryNeedsTimestamp);
}

#[test]
fn sections_must_have_the_right_shape() {
    let fields = invalid(&with_header("fields = \"none\"\n"));
    assert_eq!(fields.key(), "fields");
    assert!(matches!(fields.kind(), ProfileErrorKind::WrongType { .. }));

    let section = invalid(&with_header("timestamp = 5\n"));
    assert_eq!(section.key(), "timestamp");
    assert_eq!(
        section.kind(),
        &ProfileErrorKind::WrongType {
            expected: "table",
            found: "integer"
        }
    );
}
