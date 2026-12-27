use std::fmt;

/// A typed field value extracted from an event.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldValue {
    /// A `string` field's text, as captured.
    Text(String),
    /// An `integer` field's value.
    Integer(i64),
    /// A `float` field's value; always finite.
    Float(f64),
}

impl fmt::Display for FieldValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => formatter.write_str(text),
            Self::Integer(value) => write!(formatter, "{value}"),
            Self::Float(value) => write!(formatter, "{value}"),
        }
    }
}
