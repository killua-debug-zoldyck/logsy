/// The type of a field's values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FieldType {
    /// Text, kept as captured. The default.
    #[default]
    String,
    /// A signed 64-bit integer.
    Integer,
    /// A 64-bit floating-point number.
    Float,
}

impl FieldType {
    /// Every type, in the order they are listed in error messages.
    pub const ALL: [Self; 3] = [Self::String, Self::Integer, Self::Float];

    /// The name written in profiles: `string`, `integer` or `float`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Integer => "integer",
            Self::Float => "float",
        }
    }

    /// The type written as `name`.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// Every type name, comma-separated, for error messages.
    pub fn catalogue() -> String {
        let names: Vec<_> = Self::ALL.iter().map(|kind| kind.name()).collect();
        names.join(", ")
    }

    /// Whether values are numbers, which may have a unit.
    pub const fn is_numeric(self) -> bool {
        matches!(self, Self::Integer | Self::Float)
    }
}
