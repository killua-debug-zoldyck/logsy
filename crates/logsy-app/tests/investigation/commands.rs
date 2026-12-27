use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use logsy_app::{SourceStage, UpdateSignal, Workbench};
use logsy_model::CancellationToken;
use logsy_workspace::{SavedInvestigation, SavedTab, Workspace};

use crate::support::{DenyReading, Folder, must};

fn start() -> Workbench {
    must(Workbench::start(
        Default::default(),
        Arc::new(UpdateSignal::new(|| {})),
    ))
}

fn wait(w: &mut Workbench) {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        w.poll();
        if !w.workspace_busy()
            && !w
                .session()
                .sources()
                .iter()
                .any(|s| matches!(s.stage(), SourceStage::Opening))
        {
            break;
        }
        assert!(Instant::now() < end);
        std::thread::yield_now();
    }
}

fn snapshot(w: &Workbench) -> SavedInvestigation {
    must(
        w.session()
            .snapshot()
            .into_investigation(&CancellationToken::new())
            .ok_or("cancelled"),
    )
}

fn read(path: &Path) -> SavedInvestigation {
    must(must(Workspace::open(path)).investigation())
}

#[test]
fn commands_round_trip_and_replace_only_after_confirmation() {
    let f = Folder::new();
    let mut seed = crate::bookmarks::investigation(&f);
    let (_, view) = crate::views::paused(&Folder::new(), Some((9, 2)));
    seed.tabs = vec![
        SavedTab::Source { source: 0, view },
        SavedTab::Timeline(Default::default()),
    ];
    seed.active_tab = Some(1);
    let mut w = start();
    must(w.session_mut().restore(seed));
    wait(&mut w);
    let before = snapshot(&w);
    assert_eq!(before.bookmarks.len(), 3);
    assert_eq!(before.tabs[0], SavedTab::Source { source: 0, view });
    let path = f.0.join("saved.db");
    w.save_workspace_as(path.clone());
    wait(&mut w);
    assert_eq!(read(&path), before);
    w.save_workspace_as(path.clone());
    wait(&mut w);
    assert!(
        w.take_workspace_message()
            .unwrap()
            .contains("already exists")
    );
    w.shutdown();
    let mut next = start();
    next.open_workspace(path.clone());
    wait(&mut next);
    assert!(next.session().tabs().is_empty());
    next.confirm_workspace(false);
    wait(&mut next);
    assert_eq!(snapshot(&next), before);
    let active = next.session().active().unwrap();
    next.session_mut().close(active);
    next.save_workspace();
    wait(&mut next);
    assert_eq!(read(&path).tabs.len(), 1);
    next.open_workspace(path.clone());
    wait(&mut next);
    let previous = next.session().active();
    next.cancel_workspace();
    assert_eq!(next.session().active(), previous);
    assert_eq!(next.session().tabs().len(), 1);
    next.open_workspace(path);
    wait(&mut next);
    next.confirm_workspace(false);
    wait(&mut next);
    assert_ne!(next.session().active(), previous);
    assert!(!next.session().can_reopen());
    assert_eq!(next.session().tabs().len(), 1);
}

#[test]
fn skipped_network_tabs_and_marks_remain_on_disk() {
    let f = Folder::new();
    let mut saved = crate::bookmarks::investigation(&f);
    saved.sources[0].path = r"\\example.invalid\share\log".into();
    saved.sources.push(f.saved("local", "ok"));
    saved.tabs = vec![
        SavedTab::Source {
            source: 0,
            view: Default::default(),
        },
        SavedTab::Source {
            source: 1,
            view: Default::default(),
        },
    ];
    let p = f.0.join("mixed");
    must(must(Workspace::create(&p)).save_investigation(&saved));
    let mut w = start();
    w.open_workspace(p.clone());
    wait(&mut w);
    assert!(
        w.workspace_preview()
            .unwrap()
            .paths()
            .any(|(_, r)| r == logsy_io::PathReach::Network)
    );
    assert!(w.session().sources().is_empty());
    w.confirm_workspace(false);
    wait(&mut w);
    assert_eq!(w.session().sources().len(), 1);
    assert!(w.session().sources()[0].file().is_some());
    w.save_workspace();
    wait(&mut w);
    assert_eq!(read(&p), saved);
}

#[test]
fn failures_are_independent_and_shutdown_keeps_a_complete_save() {
    let f = Folder::new();
    let p = f.0.join("db");
    let saved = SavedInvestigation {
        sources: ["ok", "missing", "changed", "denied"]
            .map(|n| f.saved(n, "long log"))
            .into(),
        ..Default::default()
    };
    must(must(Workspace::create(&p)).save_investigation(&saved));
    must(fs::remove_file(&saved.sources[1].path));
    must(fs::write(&saved.sources[2].path, "x"));
    let _deny = DenyReading::new(&saved.sources[3].path);
    let mut w = start();
    w.open_workspace(p.clone());
    wait(&mut w);
    w.confirm_workspace(false);
    wait(&mut w);
    let sources = w.session().sources();
    assert!(sources[0].file().is_some());
    for i in [1, 3] {
        assert!(matches!(sources[i].stage(), SourceStage::Failed { .. }));
    }
    assert!(sources[2].file().unwrap().changed.is_some());
    let new = snapshot(&w);
    w.save_workspace();
    assert!(w.workspace_busy());
    w.shutdown();
    let disk = read(&p);
    assert!(disk == saved || disk == new);
    let mut w = start();
    w.open_workspace(p);
    w.shutdown();
}

#[test]
fn invalid_workspace_is_untouched() {
    let f = Folder::new();
    let p = f.0.join("other");
    must(fs::write(&p, "other"));
    let mut w = start();
    w.open_workspace(p.clone());
    wait(&mut w);
    assert!(
        w.take_workspace_message()
            .unwrap()
            .contains("not a Logsy workspace")
    );
    assert_eq!(must(fs::read(p)), b"other");
}

#[test]
fn damaged_and_newer_files_are_refused_without_writes() {
    let f = Folder::new();
    let mut w = start();
    for reason in ["damaged", "newer"] {
        let path = f.0.join(reason);
        drop(must(Workspace::create(&path)));
        let mut bytes = must(fs::read(&path));
        if reason == "newer" {
            // SQLite user_version at byte 60, big endian.
            bytes[60..64].copy_from_slice(&i32::MAX.to_be_bytes());
        } else {
            bytes.truncate(bytes.len() / 2);
        }
        must(fs::write(&path, &bytes));
        w.open_workspace(path.clone());
        wait(&mut w);
        let message = w.take_workspace_message().unwrap();
        assert!(
            message.contains(&format!("is {reason}")) || message.contains("newer version"),
            "{message}"
        );
        assert_eq!(must(fs::read(path)), bytes);
    }
}

#[test]
fn refused_replacement_keeps_the_current_tabs() {
    let f = Folder::new();
    let config = logsy_app::WorkbenchConfig {
        session: logsy_app::SessionConfig {
            tabs: must(logsy_app::TabLimit::new(1)),
            ..Default::default()
        },
        ..Default::default()
    };
    let mut w = must(Workbench::start(config, Arc::new(UpdateSignal::new(|| {}))));
    let saved = SavedInvestigation {
        sources: vec![f.saved("one", "1"), f.saved("two", "2")],
        ..Default::default()
    };
    let old = must(w.session_mut().open(&saved.sources[0].path));
    let p = f.0.join("many");
    must(must(Workspace::create(&p)).save_investigation(&saved));
    w.open_workspace(p);
    wait(&mut w);
    w.confirm_workspace(false);
    assert!(w.take_workspace_message().is_some());
    assert_eq!(w.session().active(), Some(old));
}

#[test]
fn locked_workspace_reports_the_writer_without_changing_the_file() {
    let folder = Folder::new();
    let path = folder.0.join("busy.logsy");
    drop(must(Workspace::create(&path)));
    let before = must(fs::read(&path));
    let writer = must(fs::File::options().read(true).write(true).open(&path));
    must(writer.lock());
    let mut w = start();
    w.open_workspace(path.clone());
    wait(&mut w);
    let message = w.take_workspace_message().unwrap();
    assert!(message.contains("another program is writing"), "{message}");
    drop(writer);
    assert_eq!(must(fs::read(&path)), before);
}

#[test]
fn invalid_unicode_save_as_leaves_the_name_available_for_retry() {
    use std::os::windows::ffi::OsStringExt;
    let folder = Folder::new();
    let path = folder.0.join("retry.logsy");
    let mut w = start();
    let invalid = folder.0.join(std::ffi::OsString::from_wide(&[0xd800]));
    let tab = must(w.session_mut().open(&invalid));
    wait(&mut w);
    w.save_workspace_as(path.clone());
    wait(&mut w);
    assert!(!path.exists(), "invalid source left an empty workspace");
    w.session_mut().close(tab);
    w.save_workspace_as(path.clone());
    wait(&mut w);
    assert!(read(&path).sources.is_empty());
}

#[test]
fn missing_bookmark_evidence_aborts_the_save_and_keeps_the_mark() {
    let folder = Folder::new();
    let path = folder.0.join("marks.logsy");
    let log = folder.saved("a.log", "one\n");
    let mut w = start();
    must(w.session_mut().open(&log.path));
    wait(&mut w);
    let source = &w.session().sources()[0];
    let mark = logsy_app::LinePosition {
        source: source.id(),
        generation: source.file().unwrap().generation,
        line: 2,
        offset: logsy_model::ByteOffset::new(4),
    };
    must(w.session_mut().bookmarks_mut().toggle(mark));
    w.save_workspace_as(path.clone());
    wait(&mut w);
    assert!(!path.exists());
    assert!(w.take_workspace_message().unwrap().contains("bookmark"));
    assert_eq!(snapshot(&w).bookmarks.len(), 1);
}
