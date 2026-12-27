/// Longest name of a saved document, in characters.
pub const MAX_DOCUMENT_NAME_CHARS: usize = 128;

/// What is wrong with `name` as the name of a saved document, or `None` if
/// it is fine.
pub(crate) fn name_problem(name: &str) -> Option<&'static str> {
    if name.trim().is_empty() {
        Some("the name is empty: give the document a descriptive name")
    } else if name.trim() != name {
        Some("the name starts or ends with a space: remove it")
    } else if name.chars().any(char::is_control) {
        Some("the name contains a line break or another control character: remove it")
    } else if name.chars().count() > MAX_DOCUMENT_NAME_CHARS {
        Some("the name is longer than 128 characters: shorten it")
    } else {
        None
    }
}
