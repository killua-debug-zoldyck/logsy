//! A followed source reports failed polls in its status, keeps its place,
//! and resumes without losing or repeating bytes once the path is
//! reachable again.

use logsy_io::{FollowEvent, SourceStatus};

use crate::support::{DenyRead, TempDir, append, bytes_of, follow, junction, must};

#[test]
fn an_unreachable_path_fails_polls_and_counts_them() {
    let dir = TempDir::new("denied");
    let path = dir.file("app.log", b"one\n");
    let mut source = follow(&path);
    assert_eq!(bytes_of(&must(source.poll(), "first poll")), b"one\n");
    assert_eq!(source.status(), SourceStatus::Connected);

    let deny = DenyRead::new(&path);
    append(&path, b"two\n");
    assert!(source.poll().is_err());
    assert_eq!(source.status(), SourceStatus::Retrying { failures: 1 });
    assert!(source.poll().is_err());
    assert_eq!(source.status(), SourceStatus::Retrying { failures: 2 });

    drop(deny);
    append(&path, b"three\n");
    let mut delivered = Vec::new();
    loop {
        let event = must(source.poll(), "poll after restore");
        if matches!(event, FollowEvent::Idle { .. }) {
            break;
        }
        delivered.extend(bytes_of(&event));
    }
    assert_eq!(source.status(), SourceStatus::Connected);
    // Everything written while unreachable arrives once, in order.
    assert_eq!(delivered, b"two\nthree\n");
    assert_eq!(source.generation().get(), 0);
}

#[test]
fn a_vanished_share_path_is_missing_not_a_failure_and_resumes_when_back() {
    // The source is reached through a junction, as a share is reached
    // through its mapping. Removing the junction makes the path name
    // nothing while the file and Logsy's handle stay intact. (Renaming a
    // folder that holds an open file is refused by Windows, so it cannot
    // simulate this.)
    let dir = TempDir::new("junction");
    let real = dir.path().join("real");
    must(std::fs::create_dir(&real), "create folder");
    let share = dir.path().join("share");
    junction(&share, &real);
    let path = share.join("app.log");
    must(std::fs::write(&path, b"one\n"), "write");
    let mut source = follow(&path);
    assert_eq!(bytes_of(&must(source.poll(), "first poll")), b"one\n");

    must(std::fs::remove_dir(&share), "remove the junction");
    append(&real.join("app.log"), b"two\n");
    // Bytes written before the path went away are drained, then the path
    // is reported missing; neither is a failure.
    assert_eq!(bytes_of(&must(source.poll(), "drain")), b"two\n");
    assert_eq!(must(source.poll(), "missing"), FollowEvent::Missing);
    assert_eq!(source.status(), SourceStatus::Connected);

    junction(&share, &real);
    append(&path, b"three\n");
    assert_eq!(bytes_of(&must(source.poll(), "resume")), b"three\n");
    assert_eq!(source.status(), SourceStatus::Connected);
    assert_eq!(source.generation().get(), 0);
}
