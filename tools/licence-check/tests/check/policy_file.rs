//! The policy file: one entry on each line, fields separated by `|`.

use licence_check::LicencePolicy;

fn error(text: &str) -> String {
    match LicencePolicy::parse(text) {
        Ok(_) => panic!("{text:?} was accepted"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn comments_blank_lines_and_crlf_are_accepted() {
    let text = "# The policy\r\n\r\nallow | MIT\r\n";
    assert!(LicencePolicy::parse(text).is_ok());
}

#[test]
fn an_unknown_entry_is_refused_with_its_line() {
    let message = error("allow | MIT\npermit | ISC\n");
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("permit"), "{message}");
}

#[test]
fn every_entry_has_its_exact_number_of_fields() {
    for text in [
        "allow",
        "allow | MIT | extra",
        "except | ISC | libloading",
        "except | ISC | libloading | Owner | extra",
        "vendored | SQLite | Public domain | path",
        "leave-out | self_cell | LICENSE-GPLv2",
    ] {
        assert!(error(text).contains("line 1"), "{text}");
    }
}

#[test]
fn an_empty_field_is_refused_above_all_a_missing_approval() {
    assert!(error("except | ISC | libloading | \n").contains("line 1"));
    assert!(error("allow | \n").contains("line 1"));
}

#[test]
fn a_repeated_entry_is_refused() {
    assert!(error("allow | MIT\nallow | MIT\n").contains("line 2"));
    let twice = "except | ISC | a | Owner\nexcept | ISC | a | Owner\n";
    assert!(error(twice).contains("line 2"));
}

#[test]
fn an_exception_for_a_licence_allowed_anyway_is_refused_as_misleading() {
    assert!(error("allow | MIT\nexcept | MIT | a | Owner\n").contains("line 2"));
}
