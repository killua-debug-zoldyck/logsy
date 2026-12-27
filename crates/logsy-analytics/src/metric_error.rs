use std::error::Error;
use std::fmt;

use logsy_parser::{CaptureError, FieldType, Unit};

/// Why a metric definition was rejected. Each message says how to fix it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MetricError {
    /// A metric or field name is not an identifier.
    InvalidName {
        /// The name given.
        name: String,
    },
    /// A capture metric has no type.
    MissingType,
    /// The type is not a known type name.
    UnknownType {
        /// The type given.
        value: String,
    },
    /// The type is `string`; metrics are numbers.
    NonNumericType,
    /// The unit is not in the catalogue.
    UnknownUnit {
        /// The unit given.
        value: String,
    },
    /// The pattern does not compile within the limits, asks for a line
    /// break, or lacks its named capture group.
    Capture(CaptureError),
    /// The profile has no field of that name.
    UnknownField {
        /// The field's name.
        name: String,
    },
    /// The field holds text, not numbers.
    FieldNotNumeric {
        /// The field's name.
        name: String,
    },
    /// The metric's type differs from its field's.
    TypeMismatch {
        /// The field's name.
        field: String,
        /// The field's type.
        field_type: FieldType,
        /// The metric's type.
        metric_type: FieldType,
    },
    /// The metric's unit differs from its field's.
    UnitMismatch {
        /// The field's name.
        field: String,
        /// The field's unit.
        field_unit: Option<Unit>,
        /// The metric's unit.
        metric_unit: Unit,
    },
}

impl fmt::Display for MetricError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName { name } => write!(
                formatter,
                "`{name}` is not a valid name: start with a lowercase letter and use only \
                 lowercase letters, digits and underscores, at most 64 characters"
            ),
            Self::MissingType => formatter
                .write_str("a metric read from a pattern needs a type: \"integer\" or \"float\""),
            Self::UnknownType { value } => write!(
                formatter,
                "`{value}` is not a metric type; use one of: integer, float"
            ),
            Self::NonNumericType => formatter.write_str(
                "metrics are numbers: use the type \"integer\" or \"float\", not \"string\"",
            ),
            Self::UnknownUnit { value } => write!(
                formatter,
                "`{value}` is not a known unit; use one of: {}",
                Unit::catalogue()
            ),
            Self::Capture(error) => fmt::Display::fmt(error, formatter),
            Self::UnknownField { name } => write!(
                formatter,
                "the parser profile has no field named `{name}`: add it to the profile or \
                 choose one of its numeric fields"
            ),
            Self::FieldNotNumeric { name } => write!(
                formatter,
                "the field `{name}` holds text: give it the type \"integer\" or \"float\" in the \
                 parser profile, or choose a numeric field"
            ),
            Self::TypeMismatch {
                field,
                field_type,
                metric_type,
            } => write!(
                formatter,
                "the metric's type `{}` differs from the field `{field}`'s type `{}`: remove the \
                 metric's type or make them equal",
                metric_type.name(),
                field_type.name()
            ),
            Self::UnitMismatch {
                field,
                field_unit,
                metric_unit,
            } => write!(
                formatter,
                "the metric's unit `{}` differs from the field `{field}`'s unit `{}`: remove the \
                 metric's unit or make them equal",
                metric_unit.symbol(),
                field_unit.map_or("none", Unit::symbol)
            ),
        }
    }
}

impl Error for MetricError {}
