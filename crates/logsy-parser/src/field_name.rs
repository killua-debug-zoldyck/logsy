/// Longest field name, in characters.
const MAX_FIELD_NAME_CHARS: usize = 64;

/// Whether `name` is a valid field or metric name: a lowercase ASCII letter,
/// then lowercase letters, digits or `_`, at most 64 characters. Names are
/// identifiers so that they are unambiguous in queries and charts.
pub fn is_valid_field_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|rest| rest.is_ascii_lowercase() || rest.is_ascii_digit() || rest == '_')
        && name.len() <= MAX_FIELD_NAME_CHARS
}
