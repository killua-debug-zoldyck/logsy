//! Which packages the policy is applied to, and how far an exception goes.

use licence_check::{Violation, find_violations, unused_exceptions};

use crate::support::{Use, Workspace, policy};

const MIT_ONLY: &str = "allow | MIT\n";

fn names(violations: &[Violation]) -> Vec<String> {
    violations.iter().map(ToString::to_string).collect()
}

#[test]
fn everything_compiled_is_checked_build_tools_and_tooling_included() {
    let packages = Workspace::new()
        .with("in-product", "ISC", Use::Product)
        .with("in-build", "ISC", Use::BuildTime)
        .with("in-tooling", "ISC", Use::Tooling)
        .packages();
    let found = names(&find_violations(&packages, &policy(MIT_ONLY)));
    assert_eq!(found.len(), 3, "{found:?}");
    for (violation, name) in found.iter().zip(["in-build", "in-product", "in-tooling"]) {
        assert!(violation.contains(name), "{violation}");
        assert!(violation.contains("ISC"), "{violation}");
    }
}

#[test]
fn a_package_that_is_locked_but_never_compiled_does_not_fail() {
    let packages = Workspace::new()
        .with("other-system", "GPL-3.0-only", Use::LockedOnly)
        .packages();
    assert!(find_violations(&packages, &policy(MIT_ONLY)).is_empty());
}

#[test]
fn a_package_without_a_declared_licence_fails() {
    let packages = Workspace::new()
        .with_version("silent", "1.0.0", None, Use::Product)
        .packages();
    let found = names(&find_violations(&packages, &policy(MIT_ONLY)));
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("silent 1.0.0"), "{found:?}");
}

#[test]
fn an_exception_covers_its_crate_only() {
    let policy = policy("allow | MIT\nexcept | ISC | libloading | Owner, 2026-12-19\n");
    let packages = Workspace::new()
        .with("libloading", "ISC", Use::Product)
        .with("other", "ISC", Use::Product)
        .packages();
    let found = names(&find_violations(&packages, &policy));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("other"), "{found:?}");
}

#[test]
fn an_exception_covers_its_licence_only() {
    let policy = policy("allow | MIT\nexcept | ISC | libloading | Owner, 2026-12-19\n");
    let packages = Workspace::new()
        .with("libloading", "ISC AND GPL-3.0-only", Use::Product)
        .packages();
    assert_eq!(find_violations(&packages, &policy).len(), 1);
}

#[test]
fn an_exception_combines_with_the_allowed_licences() {
    let policy = policy("allow | MIT\nexcept | Unicode-3.0 | unicode-ident | Owner, 2026-12-19\n");
    let packages = Workspace::new()
        .with(
            "unicode-ident",
            "(MIT OR Apache-2.0) AND Unicode-3.0",
            Use::BuildTime,
        )
        .packages();
    assert!(find_violations(&packages, &policy).is_empty());
}

#[test]
fn an_exception_for_an_absent_crate_is_reported_and_does_not_fail() {
    let policy = policy(
        "allow | MIT\nexcept | ISC | libloading | Owner, 2026-12-19\n\
         except | ISC | present | Owner, 2026-12-19\n",
    );
    let packages = Workspace::new()
        .with("present", "ISC", Use::Product)
        .packages();
    assert!(find_violations(&packages, &policy).is_empty());
    assert_eq!(unused_exceptions(&packages, &policy), ["libloading"]);
}
