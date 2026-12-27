//! The generated licence inventory.

use licence_check::render_inventory;

use crate::support::{Use, Workspace};

fn row<'a>(inventory: &'a str, name: &str) -> &'a str {
    inventory
        .lines()
        .find(|line| line.starts_with(&format!("| {name} |")))
        .unwrap_or_else(|| panic!("no row for {name} in:\n{inventory}"))
}

#[test]
fn every_locked_package_is_listed_with_its_use() {
    let packages = Workspace::new()
        .with("zeta", "MIT", Use::Product)
        .with("build-helper", "MIT", Use::BuildTime)
        .with("test-helper", "MIT", Use::Tooling)
        .with("other-system", "LGPL-3.0-only", Use::LockedOnly)
        .packages();
    let inventory = render_inventory(&packages);
    assert_eq!(
        row(&inventory, "zeta"),
        "| zeta | 1.0.0 | MIT | logsy-app | Yes |"
    );
    assert!(row(&inventory, "build-helper").ends_with("| Build time only |"));
    assert!(row(&inventory, "test-helper").ends_with("| Tools and tests only |"));
    assert!(row(&inventory, "other-system").ends_with("| No |"));
    assert!(inventory.contains("4 third-party packages"), "{inventory}");
    assert!(!inventory.contains("| logsy-app |  "), "{inventory}");
}

#[test]
fn the_counts_are_by_use() {
    let packages = Workspace::new()
        .with("a", "MIT", Use::Product)
        .with("b", "MIT", Use::Product)
        .with("c", "MIT", Use::Product)
        .with("d", "MIT", Use::BuildTime)
        .with("e", "MIT", Use::BuildTime)
        .with("f", "MIT", Use::Tooling)
        .with("g", "MIT", Use::LockedOnly)
        .packages();
    let inventory = render_inventory(&packages);
    for expected in [
        "| Yes | 3 |",
        "| Build time only | 2 |",
        "| Tools and tests only | 1 |",
        "| No | 1 |",
    ] {
        assert!(
            inventory.contains(expected),
            "{expected} not in {inventory}"
        );
    }
}

#[test]
fn a_package_names_what_pulls_it_in() {
    let packages = Workspace::new()
        .with("low", "MIT", Use::LockedOnly)
        .with("beta", "MIT", Use::LockedOnly)
        .depending_on("low")
        .with("alpha", "MIT", Use::LockedOnly)
        .depending_on("low")
        .packages();
    let inventory = render_inventory(&packages);
    assert_eq!(
        row(&inventory, "low"),
        "| low | 1.0.0 | MIT | alpha, beta | No |"
    );
}

#[test]
fn two_versions_of_a_crate_have_a_row_each_with_their_own_use() {
    let packages = Workspace::new()
        .with_version("twice", "2.0.0", Some("MIT"), Use::Product)
        .with_version("twice", "1.0.0", Some("ISC"), Use::LockedOnly)
        .packages();
    let inventory = render_inventory(&packages);
    let rows: Vec<_> = inventory
        .lines()
        .filter(|line| line.starts_with("| twice |"))
        .collect();
    assert_eq!(rows.len(), 2);
    assert!(rows[0].contains("1.0.0 | ISC") && rows[0].ends_with("| No |"));
    assert!(rows[1].contains("2.0.0 | MIT") && rows[1].ends_with("| Yes |"));
}

#[test]
fn the_text_is_lf_and_has_no_local_path() {
    let workspace = Workspace::new().with("zeta", "MIT", Use::Product);
    let inventory = render_inventory(&workspace.packages());
    assert!(!inventory.contains('\r'));
    assert!(!inventory.contains("logsy-licence-check-"), "{inventory}");
    assert!(inventory.ends_with("|\n"));
}
