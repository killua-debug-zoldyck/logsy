//! The third-party notices: full texts, each once, the same everywhere.

use licence_check::render_notices;

use crate::support::{Use, Workspace, must, policy};

const ALLOW: &str = "allow | MIT\nallow | Apache-2.0\n";

#[test]
fn a_package_is_listed_with_the_full_text_of_its_files() {
    let workspace = Workspace::new().with("alpha", "MIT", Use::Product);
    workspace
        .folder
        .write("alpha/LICENSE-MIT", "Copyright Alpha\n\nPermission\n");
    let notices = must(render_notices(&workspace.packages(), &policy(ALLOW)));
    assert!(notices.text.contains("alpha 1.0.0"), "{}", notices.text);
    assert!(notices.text.contains("Copyright Alpha\n\nPermission\n"));
    assert!(notices.without_text.is_empty());
}

#[test]
fn every_kind_of_licence_file_is_found_whatever_its_case() {
    let workspace = Workspace::new().with("alpha", "MIT", Use::Product);
    for (name, text) in [
        ("LICENSE", "text-1"),
        ("license-mit.txt", "text-2"),
        ("COPYING", "text-3"),
        ("UNLICENSE", "text-4"),
        ("NOTICE", "text-5"),
        ("COPYRIGHT", "text-6"),
        ("LICENCE.md", "text-7"),
        ("README.md", "not-a-licence"),
        ("src/LICENSE", "not-at-the-root"),
        ("licenses/MIT.txt", "not-a-file-at-the-root"),
    ] {
        workspace.folder.write(&format!("alpha/{name}"), text);
    }
    let notices = must(render_notices(&workspace.packages(), &policy(ALLOW)));
    for number in 1..=7 {
        assert!(notices.text.contains(&format!("text-{number}\n")));
    }
    assert!(!notices.text.contains("not-a"));
}

#[test]
fn the_same_text_appears_once_and_names_everyone_who_ships_it() {
    let workspace = Workspace::new()
        .with("alpha", "Apache-2.0", Use::Product)
        .with("beta", "Apache-2.0", Use::Product);
    workspace.folder.write("alpha/LICENSE", "Apache text\n");
    workspace
        .folder
        .write("beta/LICENSE", "Apache text  \r\n\r\n");
    let notices = must(render_notices(&workspace.packages(), &policy(ALLOW)));
    assert_eq!(notices.text.matches("Apache text").count(), 1);
    assert!(
        notices
            .text
            .contains("alpha 1.0.0 (LICENSE), beta 1.0.0 (LICENSE)")
    );
}

#[test]
fn a_package_without_a_file_is_named_and_not_skipped() {
    let workspace = Workspace::new().with("alpha", "MIT", Use::Product).with(
        "bare",
        "MIT OR Apache-2.0",
        Use::Product,
    );
    workspace.folder.write("alpha/LICENSE", "text\n");
    workspace.folder.write("bare/README.md", "none\n");
    let notices = must(render_notices(&workspace.packages(), &policy(ALLOW)));
    assert_eq!(notices.without_text, ["bare 1.0.0"]);
    let (_, missing) = must(
        notices
            .text
            .split_once("Packages that ship no licence file")
            .ok_or("no such section"),
    );
    assert!(
        missing.contains("bare 1.0.0: MIT OR Apache-2.0"),
        "{missing}"
    );
}

#[test]
fn build_time_packages_have_their_own_part_and_tooling_is_left_out() {
    let workspace = Workspace::new()
        .with("in-product", "MIT", Use::Product)
        .with("in-build", "MIT", Use::BuildTime)
        .with("in-tooling", "MIT", Use::Tooling)
        .with("locked-only", "MIT", Use::LockedOnly);
    for name in ["in-product", "in-build", "in-tooling", "locked-only"] {
        workspace
            .folder
            .write(&format!("{name}/LICENSE"), format!("text of {name}\n"));
    }
    let notices = must(render_notices(&workspace.packages(), &policy(ALLOW)));
    let product = notices.text.find("in-product 1.0.0");
    let heading = notices.text.find("Used only while Logsy is built");
    let build = notices.text.find("in-build 1.0.0");
    assert!(product.is_some() && product < heading && heading < build);
    assert!(!notices.text.contains("in-tooling"));
    assert!(!notices.text.contains("locked-only"));
}

#[test]
fn vendored_data_comes_with_its_text() {
    let workspace = Workspace::new();
    workspace
        .folder
        .write("crates/parser/LICENSE-UNICODE", "Unicode text\r\n");
    let policy = policy(
        "vendored | Zone names | Unicode-3.0 | crates/parser/LICENSE-UNICODE | Owner, 2026-12-18\n",
    );
    let notices = must(render_notices(&workspace.packages(), &policy));
    assert!(
        notices.text.contains("Zone names: Unicode-3.0"),
        "{}",
        notices.text
    );
    assert!(notices.text.contains("Unicode text\n"));
}

#[test]
fn a_vendored_text_that_is_missing_is_an_error() {
    let policy = policy("vendored | Data | Unicode-3.0 | gone.txt | Owner\n");
    let error = match render_notices(&Workspace::new().packages(), &policy) {
        Ok(_) => panic!("a missing text was accepted"),
        Err(error) => error.to_string(),
    };
    assert!(error.contains("gone.txt"), "{error}");
}

#[test]
fn a_file_of_a_licence_that_is_not_chosen_is_left_out_on_request() {
    let workspace = Workspace::new().with("dual", "Apache-2.0 OR GPL-2.0-only", Use::Product);
    workspace
        .folder
        .write("dual/LICENSE-APACHE", "Apache text\n");
    workspace.folder.write("dual/LICENSE-GPLv2", "GNU text\n");
    let text = format!("{ALLOW}leave-out | dual | LICENSE-GPLv2 | used under Apache-2.0\n");
    let notices = must(render_notices(&workspace.packages(), &policy(&text)));
    assert!(notices.text.contains("Apache text"));
    assert!(!notices.text.contains("GNU text"));
    assert!(notices.text.contains("used under Apache-2.0"));
}

#[test]
fn the_text_is_the_same_whatever_the_order_and_the_folder() {
    let render = |reversed: bool| {
        let mut names = ["alpha", "beta", "gamma"];
        if reversed {
            names.reverse();
        }
        let mut workspace = Workspace::new();
        for name in names {
            workspace = workspace.with(name, "MIT", Use::Product);
        }
        for name in names {
            workspace
                .folder
                .write(&format!("{name}/LICENSE"), format!("{name}\n"));
        }
        let text = must(render_notices(&workspace.packages(), &policy(ALLOW))).text;
        assert!(
            !text.contains("logsy-licence-check-"),
            "a local path: {text}"
        );
        assert!(!text.contains('\r'));
        text
    };
    assert_eq!(render(false), render(true));
}

#[test]
fn a_text_that_is_not_utf8_is_an_error_and_not_garbled() {
    let workspace = Workspace::new().with("alpha", "MIT", Use::Product);
    workspace
        .folder
        .write("alpha/LICENSE", b"Copyright \xA9 Alpha\n");
    let error = match render_notices(&workspace.packages(), &policy(ALLOW)) {
        Ok(_) => panic!("a garbled text was accepted"),
        Err(error) => error.to_string(),
    };
    assert!(
        error.contains("alpha") && error.contains("LICENSE"),
        "{error}"
    );
}
