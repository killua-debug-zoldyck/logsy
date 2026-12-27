use std::fmt;

/// A metric value, typed by the metric's resolved type. Integers stay
/// exact (no conversion to floating point); floats are always finite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MetricValue {
    /// An `integer` metric's value.
    Integer(i64),
    /// A `float` metric's value; always finite.
    Float(f64),
}

impl fmt::Display for MetricValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(value) => write!(formatter, "{value}"),
            Self::Float(value) => write!(formatter, "{value}"),
        }
    }
}
