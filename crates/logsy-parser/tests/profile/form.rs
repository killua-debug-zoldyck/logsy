//! The form of a profile, the text it writes and a copy under a new name
//! (UI redesign phase 6).

use logsy_parser::{
    BuiltinProfile, FieldForm, FieldType, ParserProfile, ProfileForm, ProfileLimits,
    RecordBoundary, copy_profile_text,
};

/// What a profile reads with, to compare two profiles.
fn summary(profile: &ParserProfile) -> String {
    let timestamp = profile.timestamp().map(|rule| {
        (
            rule.pattern().as_str().to_owned(),
            rule.format().as_str().to_owned(),
            rule.timezone().map(str::to_owned),
        )
    });
    let severity = profile
        .severity()
        .map(|rule| rule.pattern().as_str().to_owned());
    let fields: Vec<_> = profile
        .fields()
        .iter()
        .map(|field| {
            (
                field.name().to_owned(),
                field.pattern().as_str().to_owned(),
                field.value_type(),
                field.unit(),
            )
        })
        .collect();
    format!(
        "{:?} {timestamp:?} {severity:?} {fields:?} {:?}",
        profile.name(),
        profile.record_boundary()
    )
}

fn parsed(text: &str) -> ParserProfile {
    match ParserProfile::parse(text, &ProfileLimits::default()) {
        Ok(profile) => profile,
        Err(error) => panic!("{error}\n{text}"),
    }
}

fn form_of(text: &str) -> ProfileForm {
    match ProfileForm::read(text, &ProfileLimits::default()) {
        Ok(form) => form,
        Err(error) => panic!("{error}\n{text}"),
    }
}

#[test]
fn the_form_of_every_builtin_writes_a_text_that_parses_to_an_equal_profile() {
    for builtin in BuiltinProfile::ALL {
        let form = form_of(builtin.text());
        let written = form.to_text();
        assert_eq!(
            summary(&parsed(&written)),
            summary(&parsed(builtin.text())),
            "{builtin:?}\n{written}"
        );
        assert_eq!(form_of(&written), form, "{builtin:?}");
    }
}

/// The owner's format: generic timestamped text with a trailing `Z`, and a
/// `time_taken` integer field in milliseconds.
fn owners_form() -> ProfileForm {
    let mut form = form_of(BuiltinProfile::GenericTextUtc.text());
    form.name = "Store application log".to_owned();
    form.fields.push(FieldForm {
        name: "time_taken".to_owned(),
        pattern: r"time-taken-ms=(?<time_taken>\d+)".to_owned(),
        value_type: FieldType::Integer.name().to_owned(),
        unit: "ms".to_owned(),
    });
    form
}

#[test]
fn a_form_with_a_field_writes_the_field_and_reads_back_the_same() {
    let form = owners_form();
    let text = form.to_text();
    let profile = parsed(&text);
    assert_eq!(profile.name(), "Store application log");
    let field = &profile.fields()[0];
    assert_eq!(field.name(), "time_taken");
    assert_eq!(field.value_type(), FieldType::Integer);
    assert_eq!(field.unit().map(|unit| unit.symbol()), Some("ms"));
    assert_eq!(form_of(&text), form);
}

#[test]
fn quotes_backslashes_and_line_breaks_in_the_form_are_written_as_toml() {
    let mut form = owners_form();
    form.name = "A \"quoted\" \\ name".to_owned();
    form.fields[0].pattern = r#"say="(?<time_taken>\d+)"\s"#.to_owned();
    assert_eq!(form_of(&form.to_text()), form);
    form.name = "two\nlines".to_owned();
    assert_eq!(form_of(&form.to_text()), form);
}

#[test]
fn empty_parts_of_the_form_are_left_out_and_the_engine_names_what_is_missing() {
    let empty = ProfileForm::new("Mine");
    let text = empty.to_text();
    assert!(!text.contains("[timestamp]"), "{text}");
    assert!(!text.contains("[severity]"), "{text}");
    assert_eq!(parsed(&text).record_boundary(), RecordBoundary::EveryLine);
    // A time format without its pattern is written, so that the engine says
    // which key to fill in.
    let mut form = ProfileForm::new("Mine");
    form.time_format = "%Y-%m-%d %H:%M:%S".to_owned();
    let error = ParserProfile::parse(&form.to_text(), &ProfileLimits::default());
    let key = error.err().map(|error| error.key().to_owned());
    assert_eq!(key.as_deref(), Some("timestamp.pattern"));
}

#[test]
fn a_form_is_read_from_a_text_whose_pattern_the_engine_refuses() {
    // The form shows the mistake at its field, so it must open on it.
    let mut form = owners_form();
    form.fields[0].pattern = r"time-taken-ms=(?<taken>\d+)".to_owned();
    let text = form.to_text();
    let error = ParserProfile::parse(&text, &ProfileLimits::default()).err();
    assert_eq!(
        error.map(|error| error.key().to_owned()).as_deref(),
        Some("fields[0].pattern")
    );
    assert_eq!(form_of(&text), form);
}

#[test]
fn a_text_the_form_cannot_hold_is_refused_with_its_key() {
    let limits = ProfileLimits::default();
    for (text, key) in [
        (
            "schema_version = 1\nname = \"a\"\ncolour = \"red\"\n",
            "colour",
        ),
        (
            "schema_version = 1\nname = \"a\"\n[timestamp]\nformat = 3\n",
            "timestamp.format",
        ),
        ("schema_version = 2\nname = \"a\"\n", "schema_version"),
        (
            "schema_version = 1\nname = \"a\"\n[[fields]]\nname = \"x\"\nflavour = \"y\"\n",
            "fields[0].flavour",
        ),
        ("not = = toml", ""),
    ] {
        let error = ProfileForm::read(text, &limits).err();
        assert_eq!(
            error.map(|error| error.key().to_owned()).as_deref(),
            Some(key),
            "{text}"
        );
    }
}

#[test]
fn a_copy_of_every_builtin_parses_under_a_new_name_and_keeps_its_text() {
    let limits = ProfileLimits::default();
    for builtin in BuiltinProfile::ALL {
        let copy = match copy_profile_text(builtin.text(), &limits) {
            Ok(copy) => copy,
            Err(error) => panic!("{builtin:?}: {error}"),
        };
        let original = parsed(builtin.text());
        let profile = parsed(&copy);
        assert_eq!(profile.name(), format!("Copy of {}", original.name()));
        let renamed = summary(&profile).replacen("Copy of ", "", 1);
        assert_eq!(renamed, summary(&original), "{builtin:?}");
        // Its comments are kept.
        assert!(copy.starts_with("# Built-in profile"), "{copy}");
    }
}

#[test]
fn a_copy_of_a_long_name_stays_within_the_length_of_a_name() {
    let limits = ProfileLimits::default();
    let long = "n".repeat(128);
    let text = format!("schema_version = 1\nname = \"{long}\"\n");
    let copy = copy_profile_text(&text, &limits).map(|copy| parsed(&copy).name().to_owned());
    let name = copy.unwrap_or_default();
    assert_eq!(name.chars().count(), 128);
    assert!(name.starts_with("Copy of nnn"), "{name}");
}

#[test]
fn the_time_zone_is_asked_for_only_when_the_format_has_no_offset() {
    let mut form = ProfileForm::new("Mine");
    assert!(!form.asks_for_time_zone(), "no format yet");
    for (format, asks) in [
        ("%Y-%m-%d %H:%M:%S", true),
        ("%Y-%m-%d %H:%M:%S%z", false),
        ("%s", false),
        ("%s.%f", false),
        ("%Q", false),
    ] {
        form.time_format = format.to_owned();
        assert_eq!(form.asks_for_time_zone(), asks, "{format}");
    }
    // A zone that is there is shown, so that it can be taken out.
    form.time_zone = "UTC".to_owned();
    assert!(form.asks_for_time_zone());
}

#[test]
fn only_a_valid_format_with_an_offset_reads_one() {
    let mut form = ProfileForm::new("Mine");
    for (format, reads) in [
        ("", false),
        ("%Q", false),
        ("%Y-%m-%d %H:%M:%S", false),
        ("%Y-%m-%d %H:%M:%S%z", true),
        ("%s", true),
    ] {
        form.time_format = format.to_owned();
        assert_eq!(form.reads_offset(), reads, "{format:?}");
    }
}
