use logsy_parser::{
    CapturePattern, FieldType, ParserProfile, RegexLimits, Unit, is_valid_field_name,
};

use crate::{MetricError, MetricSourceSpec, MetricSpec};

/// Where a validated metric's values come from.
#[derive(Clone, Debug)]
pub enum MetricSource {
    /// A compiled pattern whose named capture holds the number.
    Capture(CapturePattern),
    /// A numeric field of the source's parser profile, by name.
    Field(String),
}

/// A validated metric definition: a numeric value with a unit,
/// extracted from each event by a named capture or a parser profile field.
///
/// The definition does not depend on one source: a field metric is checked
/// against each source's profile with [`resolve`](Self::resolve), because
/// different formats may define the field differently.
#[derive(Clone, Debug)]
pub struct MetricDefinition {
    name: String,
    source: MetricSource,
    value_type: Option<FieldType>,
    unit: Option<Unit>,
}

/// A metric's effective type and unit for one profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedMetric {
    value_type: FieldType,
    unit: Option<Unit>,
}

impl ResolvedMetric {
    /// The values' type: integer or float.
    pub fn value_type(&self) -> FieldType {
        self.value_type
    }

    /// The values' unit, if any.
    pub fn unit(&self) -> Option<Unit> {
        self.unit
    }
}

impl MetricDefinition {
    /// Validates `spec`, compiling a capture pattern within `limits`.
    ///
    /// # Errors
    ///
    /// Returns the first [`MetricError`] found: an invalid metric or field
    /// name, a missing, unknown or non-numeric type, an unknown unit, or a
    /// pattern that does not compile, exceeds the limits, needs a line break
    /// or lacks its named capture.
    pub fn new(spec: &MetricSpec, limits: &RegexLimits) -> Result<Self, MetricError> {
        check_name(&spec.name)?;
        let value_type = spec.value_type.as_deref().map(numeric_type).transpose()?;
        let unit = spec.unit.as_deref().map(unit).transpose()?;
        let source = match &spec.source {
            MetricSourceSpec::Capture { pattern, group } => {
                if value_type.is_none() {
                    return Err(MetricError::MissingType);
                }
                MetricSource::Capture(
                    CapturePattern::new(pattern, group, limits).map_err(MetricError::Capture)?,
                )
            }
            MetricSourceSpec::Field { name } => {
                check_name(name)?;
                MetricSource::Field(name.clone())
            }
        };
        Ok(Self {
            name: spec.name.clone(),
            source,
            value_type,
            unit,
        })
    }

    /// The metric's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where its values come from.
    pub fn source(&self) -> &MetricSource {
        &self.source
    }

    /// The metric's type and unit for sources read with `profile`.
    ///
    /// # Errors
    ///
    /// For a field metric: [`MetricError::UnknownField`] if the profile has
    /// no such field, [`MetricError::FieldNotNumeric`] if it holds text, and
    /// [`MetricError::TypeMismatch`] or [`MetricError::UnitMismatch`] if the
    /// metric states a type or unit the field does not have.
    pub fn resolve(&self, profile: &ParserProfile) -> Result<ResolvedMetric, MetricError> {
        let MetricSource::Field(name) = &self.source else {
            // `new` requires a type for a capture metric, so this is `Some`.
            return Ok(ResolvedMetric {
                value_type: self.value_type.ok_or(MetricError::MissingType)?,
                unit: self.unit,
            });
        };
        let field = profile
            .field(name)
            .ok_or_else(|| MetricError::UnknownField { name: name.clone() })?;
        if !field.value_type().is_numeric() {
            return Err(MetricError::FieldNotNumeric { name: name.clone() });
        }
        if let Some(metric_type) = self.value_type
            && metric_type != field.value_type()
        {
            return Err(MetricError::TypeMismatch {
                field: name.clone(),
                field_type: field.value_type(),
                metric_type,
            });
        }
        if let Some(metric_unit) = self.unit
            && Some(metric_unit) != field.unit()
        {
            return Err(MetricError::UnitMismatch {
                field: name.clone(),
                field_unit: field.unit(),
                metric_unit,
            });
        }
        Ok(ResolvedMetric {
            value_type: field.value_type(),
            unit: field.unit(),
        })
    }
}

fn check_name(name: &str) -> Result<(), MetricError> {
    if is_valid_field_name(name) {
        Ok(())
    } else {
        Err(MetricError::InvalidName {
            name: name.to_owned(),
        })
    }
}

fn numeric_type(name: &str) -> Result<FieldType, MetricError> {
    match FieldType::from_name(name) {
        Some(kind) if kind.is_numeric() => Ok(kind),
        Some(_) => Err(MetricError::NonNumericType),
        None => Err(MetricError::UnknownType {
            value: name.to_owned(),
        }),
    }
}

fn unit(symbol: &str) -> Result<Unit, MetricError> {
    Unit::from_symbol(symbol).ok_or_else(|| MetricError::UnknownUnit {
        value: symbol.to_owned(),
    })
}
