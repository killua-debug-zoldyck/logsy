//! Licence expressions: `OR`, `AND`, `WITH`, parentheses and the old `/`.

use licence_check::find_violations;

use crate::support::{Use, Workspace, policy};

fn allowed(expression: &str) -> bool {
    let policy = policy("allow | MIT\nallow | Apache-2.0\nallow | Zlib\n");
    let packages = Workspace::new()
        .with("some-crate", expression, Use::Product)
        .packages();
    find_violations(&packages, &policy).is_empty()
}

#[test]
fn a_single_licence_must_be_on_the_list() {
    assert!(allowed("MIT"));
    assert!(!allowed("GPL-3.0-only"));
}

#[test]
fn or_needs_one_allowed_licence() {
    assert!(allowed("GPL-2.0-only OR MIT"));
    assert!(allowed("MIT OR GPL-2.0-only"));
    assert!(!allowed("GPL-2.0-only OR ISC"));
}

#[test]
fn the_old_slash_means_or() {
    assert!(allowed("MIT/GPL-2.0-only"));
    assert!(allowed("GPL-2.0-only / MIT"));
    assert!(!allowed("GPL-2.0-only/ISC"));
}

#[test]
fn and_needs_every_licence() {
    assert!(allowed("Apache-2.0 AND MIT"));
    assert!(!allowed("Apache-2.0 AND ISC"));
    assert!(!allowed("ISC AND Apache-2.0"));
}

#[test]
fn and_binds_tighter_than_or() {
    assert!(allowed("MIT OR Apache-2.0 AND ISC"));
    assert!(allowed("ISC AND Apache-2.0 OR MIT"));
    assert!(!allowed("(MIT OR Apache-2.0) AND ISC"));
}

#[test]
fn parentheses_nest() {
    assert!(allowed("((MIT) AND (Zlib OR (ISC AND MIT)))"));
}

#[test]
fn a_licence_with_an_exception_is_a_licence_of_its_own() {
    assert!(!allowed("Apache-2.0 WITH LLVM-exception"));
    assert!(allowed("Apache-2.0 WITH LLVM-exception OR MIT"));

    let policy = policy("allow | Apache-2.0 WITH LLVM-exception\n");
    let packages = Workspace::new()
        .with("some-crate", "Apache-2.0 WITH LLVM-exception", Use::Product)
        .packages();
    assert!(find_violations(&packages, &policy).is_empty());
}

#[test]
fn what_is_not_understood_fails() {
    for expression in [
        "",
        " ",
        "MIT OR",
        "OR MIT",
        "AND",
        "MIT Apache-2.0",
        "MIT or GPL-2.0-only",
        "(MIT",
        "MIT)",
        "()",
        "MIT WITH",
        "WITH MIT",
        "MIT WITH (Zlib)",
        "MIT, Apache-2.0",
        "MIT+",
        "MIT//Zlib",
        "mit",
    ] {
        assert!(!allowed(expression), "{expression:?} was accepted");
    }
}

#[test]
fn a_deeply_nested_expression_fails_instead_of_overflowing_the_stack() {
    let nested = format!("{}MIT{}", "(".repeat(100_000), ")".repeat(100_000));
    assert!(!allowed(&nested));
}
