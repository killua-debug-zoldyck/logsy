//! The allowlist is plain text: `crate -> dependency, dependency`, one crate
//! per line, `#` comments and blank lines ignored.

use arch_check::check;

use crate::support::Metadata;

fn single_crate() -> String {
    Metadata::new().member("logsy-model").to_json()
}

#[test]
fn comments_and_blank_lines_are_ignored() {
    let allowlist = "# shared types\n\nlogsy-model ->   # no Logsy dependencies\n";
    let violations = check(&single_crate(), allowlist)
        .unwrap_or_else(|error| panic!("allowlist should parse: {error}"));
    assert!(violations.is_empty(), "violations were: {violations:?}");
}

#[test]
fn line_without_arrow_is_rejected_with_its_line_number() {
    let error = check(&single_crate(), "# header\nlogsy-model logsy-io\n")
        .expect_err("a line without `->` is malformed");
    let message = error.to_string();
    assert!(message.contains("line 2"), "message was: {message}");
    assert!(message.contains("->"), "message was: {message}");
}

#[test]
fn duplicate_crate_entry_is_rejected() {
    let error = check(&single_crate(), "logsy-model ->\nlogsy-model ->\n")
        .expect_err("a crate may appear only once");
    let message = error.to_string();
    assert!(message.contains("logsy-model"), "message was: {message}");
    assert!(message.contains("line 2"), "message was: {message}");
}

#[test]
fn malformed_metadata_is_an_error_not_a_pass() {
    let error = check("{ not json", "logsy-model ->\n").expect_err("metadata must parse");
    assert!(
        error.to_string().contains("metadata"),
        "message was: {error}"
    );
}

#[test]
fn metadata_without_resolve_graph_is_an_error() {
    let error = check(r#"{"packages":[],"workspace_members":[]}"#, "")
        .expect_err("`cargo metadata --no-deps` output cannot be checked");
    assert!(
        error.to_string().contains("resolve"),
        "message was: {error}"
    );
}
