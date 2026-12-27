//! Output of Cargo that does not fit together is an error, never a pass.

use licence_check::Packages;

use crate::support::{Use, Workspace};

#[test]
fn a_tree_line_that_is_no_package_is_an_error() {
    let workspace = Workspace::new();
    for line in ["just-a-name", "name 1.0.0", "[build-dependencies]"] {
        let mut trees = workspace.trees();
        trees.workspace.push_str(line);
        let Err(error) = Packages::new(&workspace.metadata(), &trees) else {
            panic!("{line:?} was accepted");
        };
        assert!(error.to_string().contains("cargo tree"), "{error}");
    }
}

#[test]
fn a_compiled_package_that_the_metadata_lacks_is_an_error() {
    let workspace = Workspace::new().with("known", "MIT", Use::Product);
    let mut trees = workspace.trees();
    trees.product.push_str("known v2.0.0\n");
    let Err(error) = Packages::new(&workspace.metadata(), &trees) else {
        panic!("an unknown package was accepted");
    };
    assert!(error.to_string().contains("known 2.0.0"), "{error}");
}

#[test]
fn metadata_that_cannot_be_read_is_an_error() {
    let trees = Workspace::new().trees();
    for metadata in ["{ not json", "{}", r#"{"packages":[]}"#] {
        assert!(Packages::new(metadata, &trees).is_err(), "{metadata}");
    }
}
