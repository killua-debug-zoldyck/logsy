/// A metric as the user describes it, before validation: names and choices
/// as text, as they come from a form or a saved configuration.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MetricSpec {
    /// The metric's name: an identifier such as `queue_depth`.
    pub name: String,
    /// Where values come from.
    pub source: MetricSourceSpec,
    /// `integer` or `float`. Required for a capture; for a field, optional
    /// and, if given, must match the field's type.
    pub value_type: Option<String>,
    /// A unit symbol from the catalogue (`ms`, `count`, …). Optional; for a
    /// field, if given, must match the field's unit.
    pub unit: Option<String>,
}

/// Where a metric's values come from, as the user describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MetricSourceSpec {
    /// A regular expression whose named capture `group` holds the number,
    /// such as `QueueDepth=(?<depth>\d+)` with group `depth`.
    Capture {
        /// The regular expression.
        pattern: String,
        /// The name of the capture group.
        group: String,
    },
    /// A numeric field of the source's parser profile.
    Field {
        /// The field's name.
        name: String,
    },
}

impl Default for MetricSourceSpec {
    fn default() -> Self {
        Self::Field {
            name: String::new(),
        }
    }
}
