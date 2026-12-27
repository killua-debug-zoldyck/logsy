//! Shared helpers: a temporary folder, an ACL guard, records and the state
//! shared between the writers and the monitor.

use std::fmt::Display;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// How long any wait may go without progress before the test fails, so a
/// defect can never hang the test or leave a thread behind.
pub const DEADLINE: Duration = Duration::from_secs(15);

/// Rounds of rotations, truncations and outages: `LOGSY_STRESS_ROUNDS`, or
/// 3 for the short default run.
pub fn rounds() -> u64 {
    std::env::var("LOGSY_STRESS_ROUNDS")
        .ok()
        .and_then(|text| text.parse().ok())
        .filter(|rounds| *rounds > 0)
        .unwrap_or(3)
}

/// A fresh folder under the system temp directory, removed when dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(name: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-io-stress-{}-{name}-{unique}",
            std::process::id()
        ));
        must(fs::create_dir_all(&path), "create temp dir");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// One record: `{tag}-{seq:08}` and a line feed. Records are the unit of
/// loss and duplication.
pub fn record(tag: &str, seq: u64) -> Vec<u8> {
    format!("{tag}-{seq:08}\n").into_bytes()
}

/// Appends `bytes` with one write through a fresh append handle.
pub fn append(path: &Path, bytes: &[u8]) {
    let mut file = must(
        OpenOptions::new().append(true).create(true).open(path),
        "open for append",
    );
    must(file.write_all(bytes), "append");
}

/// Denies the current user permission to read `path`'s data until
/// dropped, when the deny entry is removed again (also on panic), so the
/// file always stays deletable. Writers can still append.
pub struct DenyRead {
    path: PathBuf,
    user: String,
}

impl DenyRead {
    pub fn new(path: &Path) -> Self {
        let output = must(Command::new("whoami").output(), "run whoami");
        let user = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        let status = must(
            Command::new("icacls")
                .arg(path)
                .args(["/deny", &format!("{user}:(RD)")])
                .output(),
            "run icacls",
        );
        assert!(status.status.success(), "icacls /deny: {status:?}");
        Self {
            path: path.to_owned(),
            user,
        }
    }
}

impl Drop for DenyRead {
    fn drop(&mut self) {
        let _ = Command::new("icacls")
            .arg(&self.path)
            .args(["/remove:d", &self.user])
            .output();
    }
}

/// What a writer and the monitor share about one source.
#[derive(Debug, Default)]
pub struct Progress {
    /// Records the writers finished writing.
    pub written: AtomicU64,
    /// Complete records the monitor delivered.
    pub delivered: AtomicU64,
    /// The newest generation the monitor started.
    pub generation: AtomicU64,
    /// The most consecutive failures the monitor reported.
    pub max_failures: AtomicU32,
    /// Writers still writing.
    pub writers: AtomicU32,
    /// Set when the monitor's loop failed, so writers stop waiting.
    pub aborted: AtomicBool,
}

impl Progress {
    pub fn with_writers(writers: u32) -> Self {
        Self {
            writers: AtomicU32::new(writers),
            ..Self::default()
        }
    }

    pub fn is_done(&self) -> bool {
        self.writers.load(Ordering::SeqCst) == 0
    }

    /// Waits until `ready` holds, failing the test after [`DEADLINE`].
    pub fn wait(&self, what: &str, ready: impl Fn(&Self) -> bool) {
        let started = Instant::now();
        while !ready(self) {
            assert!(
                !self.aborted.load(Ordering::SeqCst),
                "the monitor failed while waiting for {what}"
            );
            assert!(
                started.elapsed() < DEADLINE,
                "timed out waiting for {what}: {self:?}"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Waits until the monitor delivered every record written so far.
    pub fn wait_caught_up(&self, what: &str) {
        self.wait(what, |progress| {
            progress.delivered.load(Ordering::SeqCst) == progress.written.load(Ordering::SeqCst)
        });
    }
}

/// Tells every writer to stop waiting when dropped during a panic of the
/// monitor's loop.
pub struct AbortOnPanic<'a>(pub &'a [Progress]);

impl Drop for AbortOnPanic<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            for progress in self.0 {
                progress.aborted.store(true, Ordering::SeqCst);
            }
        }
    }
}

/// Marks a writer finished when dropped, also when it panics, so the
/// monitor's loop ends.
pub struct WriterDone<'a>(pub &'a Progress);

impl Drop for WriterDone<'_> {
    fn drop(&mut self) {
        self.0.writers.fetch_sub(1, Ordering::SeqCst);
    }
}
