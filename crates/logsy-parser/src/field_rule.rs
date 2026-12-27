use crate::{CapturePattern, FieldType, Unit};

/// A named value a profile extracts from each event: the pattern's capture
/// group of the same name holds it.
#[derive(Clone, Debug)]
pub struct FieldRule {
    pub(crate) name: String,
    pub(crate) pattern: CapturePattern,
    pub(crate) value_type: FieldType,
    pub(crate) unit: Option<Unit>,
}

impl FieldRule {
    /// The field's name: a lowercase identifier, unique in the profile.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The pattern; its capture group has the field's name.
    pub fn pattern(&self) -> &CapturePattern {
        &self.pattern
    }

    /// The type of the captured values.
    pub fn value_type(&self) -> FieldType {
        self.value_type
    }

    /// The unit of the values, for numeric fields that give one.
    pub fn unit(&self) -> Option<Unit> {
        self.unit
    }
}
