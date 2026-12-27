//! Maps a profile's TOML document onto the schema, one section at a time.
//! The schema itself is documented in `docs/how-it-works/parser-profiles.html`.

use std::ops::Range;

use logsy_document::{Located, Section, read_document};
use logsy_search::RegexLimits;

use crate::{
    CaptureError, CapturePattern, FieldRule, FieldType, PROFILE_SCHEMA_VERSION, ParserProfile,
    PlacingNeeds, ProfileError, ProfileErrorKind, ProfileLimits, RecordBoundary, SeverityRule,
    SourceTimeZone, TimestampFormat, TimestampRule, Unit, is_valid_field_name,
};

pub(crate) const ROOT_KEYS: [&str; 6] = [
    "schema_version",
    "name",
    "timestamp",
    "severity",
    "fields",
    "multiline",
];
pub(crate) const TIMESTAMP_KEYS: [&str; 3] = ["pattern", "format", "timezone"];
pub(crate) const SEVERITY_KEYS: [&str; 1] = ["pattern"];
pub(crate) const FIELD_KEYS: [&str; 4] = ["name", "pattern", "type", "unit"];
pub(crate) const MULTILINE_KEYS: [&str; 1] = ["strategy"];

/// Longest profile name, in characters: enough for any descriptive title.
pub(crate) const MAX_NAME_CHARS: usize = 128;
/// Field names taken by the profile's own sections.
const RESERVED_FIELD_NAMES: [&str; 2] = ["timestamp", "severity"];

/// The name of a profile's text, without looking at anything else in it, so
/// that no pattern is compiled.
pub(crate) fn map_profile_name(text: &str, limits: &ProfileLimits) -> Result<String, ProfileError> {
    read_document(
        text,
        limits.max_profile_len(),
        PROFILE_SCHEMA_VERSION,
        map_name,
    )
}

pub(crate) fn map_profile(
    text: &str,
    limits: &ProfileLimits,
) -> Result<ParserProfile, ProfileError> {
    read_document(
        text,
        limits.max_profile_len(),
        PROFILE_SCHEMA_VERSION,
        |root| map_root(root, limits),
    )
}

fn map_root(root: &Section<'_, '_>, limits: &ProfileLimits) -> Result<ParserProfile, ProfileError> {
    root.reject_unknown_keys(&ROOT_KEYS)?;

    let name = map_name(root)?;
    let regex = limits.regex();
    let timestamp = root
        .table("timestamp")?
        .map(|section| map_timestamp(&section, &regex))
        .transpose()?;
    let severity = root
        .table("severity")?
        .map(|section| map_severity(&section, &regex))
        .transpose()?;
    let fields = map_fields(root, limits)?;
    let record_boundary = map_boundary(root, timestamp.is_some())?;
    Ok(ParserProfile {
        name,
        timestamp,
        severity,
        fields,
        record_boundary,
    })
}

/// An error about `key` of `section`, located at `span` or, without one, at
/// the section itself.
fn problem_at(
    section: &Section<'_, '_>,
    key: &str,
    span: Option<Range<usize>>,
    kind: ProfileErrorKind,
) -> ProfileError {
    ProfileError::new(section.locate(key, span), kind)
}

fn map_name(root: &Section<'_, '_>) -> Result<String, ProfileError> {
    let name = root.required_string("name")?;
    let trimmed = name.value.trim();
    let reason = if trimmed.is_empty() {
        "the profile name is empty: give the profile a descriptive name"
    } else if trimmed.chars().count() > MAX_NAME_CHARS {
        "the profile name is longer than 128 characters: shorten it"
    } else {
        return Ok(trimmed.to_owned());
    };
    Err(problem_at(
        root,
        "name",
        Some(name.span),
        ProfileErrorKind::InvalidValue { reason },
    ))
}

fn map_timestamp(
    section: &Section<'_, '_>,
    regex: &RegexLimits,
) -> Result<TimestampRule, ProfileError> {
    section.reject_unknown_keys(&TIMESTAMP_KEYS)?;
    let pattern = capture(section, "timestamp", regex)?;
    Ok(TimestampRule {
        pattern,
        format: map_format(section)?,
        zone: map_zone(section)?,
    })
}

/// What the timestamps of a profile's text need, from its `[timestamp]`
/// format and zone only, so that no pattern is compiled.
pub(crate) fn map_placing_needs(
    text: &str,
    limits: &ProfileLimits,
) -> Result<PlacingNeeds, ProfileError> {
    read_document(
        text,
        limits.max_profile_len(),
        PROFILE_SCHEMA_VERSION,
        |root| {
            let Some(section) = root.table("timestamp")? else {
                return Ok(PlacingNeeds::default());
            };
            let format = map_format(&section)?;
            let zone = map_zone(&section)?;
            Ok(PlacingNeeds::of_format(&format, zone.is_some()))
        },
    )
}

fn map_format(section: &Section<'_, '_>) -> Result<TimestampFormat, ProfileError> {
    let format = section.required_string("format")?;
    TimestampFormat::parse(format.value).map_err(|error| {
        problem_at(
            section,
            "format",
            Some(format.span),
            ProfileErrorKind::Format(error),
        )
    })
}

fn map_zone(section: &Section<'_, '_>) -> Result<Option<SourceTimeZone>, ProfileError> {
    section
        .string("timezone")?
        .map(|zone| {
            let trimmed = zone.value.trim();
            if trimmed.is_empty() {
                Err(problem_at(
                    section,
                    "timezone",
                    Some(zone.span),
                    ProfileErrorKind::InvalidValue {
                        reason: "the time zone is empty: give an IANA name such as \
                                 \"America/Toronto\", or remove the key",
                    },
                ))
            } else {
                SourceTimeZone::from_name(trimmed).map_err(|error| {
                    problem_at(
                        section,
                        "timezone",
                        Some(zone.span),
                        ProfileErrorKind::TimeZone(error),
                    )
                })
            }
        })
        .transpose()
}

fn map_severity(
    section: &Section<'_, '_>,
    regex: &RegexLimits,
) -> Result<SeverityRule, ProfileError> {
    section.reject_unknown_keys(&SEVERITY_KEYS)?;
    Ok(SeverityRule {
        pattern: capture(section, "severity", regex)?,
    })
}

fn map_fields(
    root: &Section<'_, '_>,
    limits: &ProfileLimits,
) -> Result<Vec<FieldRule>, ProfileError> {
    let (sections, span) = root.tables("fields")?;
    if sections.len() > limits.max_fields() {
        return Err(problem_at(
            root,
            "fields",
            span,
            ProfileErrorKind::TooManyFields {
                count: sections.len(),
                max: limits.max_fields(),
            },
        ));
    }
    let regex = limits.regex();
    let mut fields: Vec<FieldRule> = Vec::with_capacity(sections.len());
    for section in &sections {
        let field = map_field(section, &regex)?;
        if fields.iter().any(|existing| existing.name == field.name) {
            let name = section.required_string("name")?;
            return Err(problem_at(
                section,
                "name",
                Some(name.span),
                ProfileErrorKind::DuplicateField { name: field.name },
            ));
        }
        fields.push(field);
    }
    Ok(fields)
}

fn map_field(section: &Section<'_, '_>, regex: &RegexLimits) -> Result<FieldRule, ProfileError> {
    section.reject_unknown_keys(&FIELD_KEYS)?;
    let name = section.required_string("name")?;
    check_field_name(section, &name)?;
    let pattern = capture(section, name.value, regex)?;
    let value_type = match section.string("type")? {
        None => FieldType::default(),
        Some(kind) => FieldType::from_name(kind.value).ok_or_else(|| {
            problem_at(
                section,
                "type",
                Some(kind.span),
                ProfileErrorKind::UnknownChoice {
                    value: kind.value.to_owned(),
                    allowed: FieldType::catalogue(),
                },
            )
        })?,
    };
    let unit = section
        .string("unit")?
        .map(|unit| {
            let parsed = Unit::from_symbol(unit.value).ok_or_else(|| {
                problem_at(
                    section,
                    "unit",
                    Some(unit.span.clone()),
                    ProfileErrorKind::UnknownChoice {
                        value: unit.value.to_owned(),
                        allowed: Unit::catalogue(),
                    },
                )
            })?;
            if value_type.is_numeric() {
                Ok(parsed)
            } else {
                Err(problem_at(
                    section,
                    "unit",
                    Some(unit.span),
                    ProfileErrorKind::UnitOnText,
                ))
            }
        })
        .transpose()?;
    Ok(FieldRule {
        name: name.value.to_owned(),
        pattern,
        value_type,
        unit,
    })
}

fn check_field_name(section: &Section<'_, '_>, name: &Located<&str>) -> Result<(), ProfileError> {
    let text = name.value;
    if RESERVED_FIELD_NAMES.contains(&text) {
        return Err(problem_at(
            section,
            "name",
            Some(name.span.clone()),
            ProfileErrorKind::ReservedFieldName {
                name: text.to_owned(),
            },
        ));
    }
    if is_valid_field_name(text) {
        Ok(())
    } else {
        Err(problem_at(
            section,
            "name",
            Some(name.span.clone()),
            ProfileErrorKind::InvalidFieldName {
                name: text.to_owned(),
            },
        ))
    }
}

fn map_boundary(
    root: &Section<'_, '_>,
    has_timestamp: bool,
) -> Result<RecordBoundary, ProfileError> {
    let Some(section) = root.table("multiline")? else {
        return Ok(RecordBoundary::default());
    };
    section.reject_unknown_keys(&MULTILINE_KEYS)?;
    let strategy = section.required_string("strategy")?;
    let boundary = RecordBoundary::from_name(strategy.value).ok_or_else(|| {
        let names: Vec<_> = RecordBoundary::ALL.iter().map(|kind| kind.name()).collect();
        problem_at(
            &section,
            "strategy",
            Some(strategy.span.clone()),
            ProfileErrorKind::UnknownChoice {
                value: strategy.value.to_owned(),
                allowed: names.join(", "),
            },
        )
    })?;
    if boundary == RecordBoundary::TimestampBoundary && !has_timestamp {
        return Err(problem_at(
            &section,
            "strategy",
            Some(strategy.span),
            ProfileErrorKind::BoundaryNeedsTimestamp,
        ));
    }
    Ok(boundary)
}

/// Compiles the section's `pattern`, which must capture `group`.
fn capture(
    section: &Section<'_, '_>,
    group: &str,
    regex: &RegexLimits,
) -> Result<CapturePattern, ProfileError> {
    let pattern = section.required_string("pattern")?;
    CapturePattern::new(pattern.value, group, regex).map_err(|error| {
        let kind = match error {
            CaptureError::Pattern(error) => ProfileErrorKind::Pattern(error),
            CaptureError::MissingCapture { group } => ProfileErrorKind::MissingCapture { group },
        };
        problem_at(section, "pattern", Some(pattern.span), kind)
    })
}
