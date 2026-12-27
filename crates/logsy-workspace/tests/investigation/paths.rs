use std::fs;

use logsy_io::PathReach;
use logsy_workspace::{SavedInvestigation, Workspace, WorkspaceError};

use crate::support::{Folder, full, load, must, plain, saved};

#[test]
fn the_paths_are_listed_with_network_ones_flagged() {
    let folder = Folder::new();
    let paths: Vec<_> = full(&folder)
        .paths()
        .map(|(path, reach)| (path.display().to_string(), reach))
        .collect();
    let expected = [
        (r"C:\logs\it's\app.log", PathReach::Drive),
        (r"\\server\share\app.log", PathReach::Network),
        (r"\\?\C:\very\long.log", PathReach::Drive),
    ];
    let expected = expected.map(|(path, reach)| (path.to_owned(), reach));
    assert_eq!(paths, expected);
}

#[test]
fn reading_a_workspace_touches_no_source() {
    let folder = Folder::new();
    let path = folder.workspace();
    // A folder that would notice: the file is held so that nothing can open
    // it, and it is listed with a path that does not exist as well.
    let held = folder.0.join("held.log");
    must(fs::write(&held, "x"));
    let investigation = SavedInvestigation {
        sources: vec![
            plain(must(held.to_str().ok_or("path"))),
            plain(r"\\logsy-test.invalid\share\app.log"),
        ],
        ..SavedInvestigation::default()
    };
    saved(&path, &investigation);
    let _lock = {
        use std::os::windows::fs::OpenOptionsExt;
        must(fs::OpenOptions::new().read(true).share_mode(0).open(&held))
    };
    let started = std::time::Instant::now();
    assert_eq!(load(&path), investigation);
    // Looking up the server would take seconds.
    assert!(started.elapsed().as_millis() < 1_000);
}

#[test]
fn a_path_that_cannot_be_stored_exactly_is_refused_with_its_source() {
    use std::os::windows::ffi::OsStringExt;
    let folder = Folder::new();
    let path = folder.workspace();
    let mut workspace = must(Workspace::create(&path));
    let mut name: Vec<u16> = r"C:\bad".encode_utf16().collect();
    name.push(0xD800);
    let mut source = plain("x");
    source.path = std::ffi::OsString::from_wide(&name).into();
    for path in [source.path.clone(), "relative.log".into(), "".into()] {
        source.path = path;
        let investigation = SavedInvestigation {
            sources: vec![plain(r"C:\good.log"), source.clone()],
            ..SavedInvestigation::default()
        };
        let error = workspace
            .save_investigation(&investigation)
            .expect_err("refused");
        assert!(
            matches!(error, WorkspaceError::InvalidState { .. }),
            "{error}"
        );
        assert!(error.to_string().contains("sources[1].path"), "{error}");
    }
    assert_eq!(
        must(workspace.investigation()),
        SavedInvestigation::default()
    );
}
