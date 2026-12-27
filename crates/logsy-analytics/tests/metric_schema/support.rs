//! Shared helpers: building specs and profiles.

use std::fmt::Display;

use logsy_analytics::{MetricDefinition, MetricError, MetricSourceSpec, MetricSpec};
use logsy_parser::{ParserProfile, ProfileLimits, RegexLimits};

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// A metric read from a named capture.
pub fn capture_spec(
    name: &str,
    pattern: &str,
    group: &str,
    value_type: Option<&str>,
    unit: Option<&str>,
) -> MetricSpec {
    MetricSpec {
        name: name.to_owned(),
        source: MetricSourceSpec::Capture {
            pattern: pattern.to_owned(),
            group: group.to_owned(),
        },
        value_type: value_type.map(str::to_owned),
        unit: unit.map(str::to_owned),
    }
}

/// A metric read from a parser profile field.
pub fn field_spec(
    name: &str,
    field: &str,
    value_type: Option<&str>,
    unit: Option<&str>,
) -> MetricSpec {
    MetricSpec {
        name: name.to_owned(),
        source: MetricSourceSpec::Field {
            name: field.to_owned(),
        },
        value_type: value_type.map(str::to_owned),
        unit: unit.map(str::to_owned),
    }
}

/// Validates `spec` with the default regex limits.
pub fn define(spec: &MetricSpec) -> Result<MetricDefinition, MetricError> {
    MetricDefinition::new(spec, &RegexLimits::default())
}

/// A profile with numeric and text fields.
pub fn profile() -> ParserProfile {
    let text = "schema_version = 1\nname = \"p\"\n\
        [[fields]]\nname = \"processing_time\"\npattern = 'ProcessingTime=(?<processing_time>\\d+)ms'\ntype = \"integer\"\nunit = \"ms\"\n\
        [[fields]]\nname = \"ratio\"\npattern = 'ratio=(?<ratio>\\S+)'\ntype = \"float\"\n\
        [[fields]]\nname = \"user\"\npattern = 'user=(?<user>\\w+)'\n";
    must(
        ParserProfile::parse(text, &ProfileLimits::default()),
        "profile",
    )
}
