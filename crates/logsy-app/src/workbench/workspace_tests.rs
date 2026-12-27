use std::sync::{Arc, mpsc};
use std::time::Duration;

use super::workspace::SaveTarget;
use crate::{UpdateSignal, Workbench};

#[test]
fn cancelling_a_blocked_save_releases_controls_and_prevents_a_late_write() {
    let folder = std::env::temp_dir().join(format!("logsy-blocked-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let path = folder.join("blocked.logsy");
    let mut w = Workbench::start(Default::default(), Arc::new(UpdateSignal::new(|| {}))).unwrap();
    let (entered, started) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    w.start_save(SaveTarget::New(path.clone()), move |_| {
        entered.send(()).map_err(|e| e.to_string())?;
        wait.recv_timeout(Duration::from_secs(10))
            .map_err(|e| e.to_string())?;
        Ok(Default::default())
    });
    started.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(w.can_cancel_save());
    w.cancel_workspace();
    assert!(!w.workspace_busy());
    let retry = folder.join("retry.logsy");
    w.save_workspace_as(retry.clone());
    let start = std::time::Instant::now();
    while w.workspace_busy() {
        assert!(start.elapsed() < Duration::from_secs(5));
        w.poll();
        std::thread::yield_now();
    }
    assert!(retry.exists());
    release.send(()).unwrap();
    w.shutdown();
    assert!(!path.exists());
    std::fs::remove_dir_all(folder).unwrap();
}

/// A workbench and a folder of its own for workspace files.
fn with_folder(name: &str) -> (Workbench, std::path::PathBuf) {
    let folder = std::env::temp_dir().join(format!("logsy-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir(&folder).unwrap();
    let w = Workbench::start(Default::default(), Arc::new(UpdateSignal::new(|| {}))).unwrap();
    (w, folder)
}

fn settle(w: &mut Workbench) {
    let start = std::time::Instant::now();
    while w.workspace_busy() {
        assert!(start.elapsed() < Duration::from_secs(10));
        w.poll();
        std::thread::yield_now();
    }
    w.poll();
}

#[test]
fn saving_to_close_says_close_once_when_it_is_saved() {
    let (mut w, folder) = with_folder("save-close");
    w.save_workspace_as(folder.join("case.logsy"));
    settle(&mut w);
    assert_eq!(w.take_close_after_save(), None, "nothing asked to close");
    w.save_and_close();
    assert_eq!(w.take_close_after_save(), None, "not saved yet");
    settle(&mut w);
    assert_eq!(w.take_close_after_save(), Some(true));
    assert_eq!(w.take_close_after_save(), None, "once");
    w.shutdown();
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_save_to_close_that_fails_or_cannot_start_keeps_logsy_open() {
    let (mut w, folder) = with_folder("save-close-fails");
    // No workspace is named, so nothing is saved.
    w.save_and_close();
    assert_eq!(w.take_close_after_save(), Some(false));
    let path = folder.join("gone.logsy");
    w.save_workspace_as(path.clone());
    settle(&mut w);
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    w.save_and_close();
    settle(&mut w);
    assert_eq!(w.take_close_after_save(), Some(false));
    assert!(w.take_workspace_message().is_some(), "the reason is said");
    w.shutdown();
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_cancelled_save_to_close_keeps_logsy_open() {
    let (mut w, folder) = with_folder("save-close-cancel");
    let (entered, started) = mpsc::channel();
    let (release, wait) = mpsc::channel::<()>();
    w.start_save(SaveTarget::New(folder.join("late.logsy")), move |_| {
        entered.send(()).map_err(|e| e.to_string())?;
        wait.recv_timeout(Duration::from_secs(10))
            .map_err(|e| e.to_string())?;
        Ok(Default::default())
    });
    started.recv_timeout(Duration::from_secs(10)).unwrap();
    w.workspace.closing = super::workspace::Closing::AfterSave;
    w.cancel_workspace();
    assert_eq!(w.take_close_after_save(), Some(false));
    // A save already under way is not taken for the one that closes.
    release.send(()).unwrap();
    w.shutdown();
    std::fs::remove_dir_all(folder).unwrap();
}
