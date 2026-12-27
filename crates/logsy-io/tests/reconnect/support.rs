//! Shared helpers: a temporary folder, a writer, an ACL guard and
//! configurations.

use std::fmt::Display;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use logsy_io::{EncodingChoice, FollowEvent, FollowedSource, PollConfig, ReadLimits, RetryPolicy};

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// A fresh folder under the system temp directory, removed when dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(name: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-io-reconnect-{}-{name}-{unique}",
            std::process::id()
        ));
        must(fs::create_dir_all(&path), "create temp dir");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        must(fs::write(&path, bytes), "write");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn append(path: &Path, bytes: &[u8]) {
    let mut file = must(
        OpenOptions::new().append(true).open(path),
        "open for append",
    );
    must(file.write_all(bytes), "append");
}

/// The current user as `icacls` names it (`DOMAIN\user`).
fn current_user() -> String {
    let output = must(Command::new("whoami").output(), "run whoami");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn icacls(path: &Path, args: &[&str]) {
    let status = must(
        Command::new("icacls").arg(path).args(args).output(),
        "run icacls",
    );
    assert!(status.status.success(), "icacls {args:?}: {status:?}");
}

/// Denies the current user permission to read `path`'s data until
/// dropped, when the deny entry is removed again, so the file always stays
/// deletable. Only read-data is denied (`RD`), so a writer can still
/// append; a full read deny (`R`) also denies `SYNCHRONIZE`, which every
/// open needs.
pub struct DenyRead {
    path: PathBuf,
    user: String,
}

impl DenyRead {
    pub fn new(path: &Path) -> Self {
        let user = current_user();
        icacls(path, &["/deny", &format!("{user}:(RD)")]);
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

/// Makes `link` a directory junction to `target` (`mklink /J`).
pub fn junction(link: &Path, target: &Path) {
    let output = must(
        Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(link)
            .arg(target)
            .output(),
        "run mklink",
    );
    assert!(output.status.success(), "mklink /J: {output:?}");
}

pub fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

/// Polls every 100 ms, backing off to 800 ms, at most 16 reads per
/// reconcile.
pub fn poll_config() -> PollConfig {
    must(PollConfig::new(ms(100), ms(800), 16), "poll config")
}

/// Retries after 1 s, doubling to 4 s, giving up after 3 failures.
pub fn retry_policy() -> RetryPolicy {
    must(RetryPolicy::new(ms(1000), ms(4000), 3), "retry policy")
}

pub fn follow(path: &Path) -> FollowedSource {
    must(
        FollowedSource::open(path, EncodingChoice::Detect, ReadLimits::default()),
        "follow",
    )
}

/// What a poll delivered: its bytes, or an empty vector for other events.
pub fn bytes_of(event: &FollowEvent<'_>) -> Vec<u8> {
    match event {
        FollowEvent::Appended { bytes, .. } => bytes.to_vec(),
        _ => Vec::new(),
    }
}
