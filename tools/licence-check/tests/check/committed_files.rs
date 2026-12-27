//! A committed file is current when only its line endings differ.

use licence_check::is_current;

#[test]
fn line_endings_of_a_checkout_do_not_matter() {
    assert!(is_current("a\nb\n", "a\nb\n"));
    assert!(is_current("a\r\nb\r\n", "a\nb\n"));
}

#[test]
fn anything_else_does() {
    assert!(!is_current("a\nb\n", "a\nc\n"));
    assert!(!is_current("a\n", "a\nb\n"));
    assert!(!is_current("", "a\n"));
    assert!(!is_current("a\nb", "a\nb\n"));
    assert!(!is_current("a\rb\n", "a\nb\n"));
}
