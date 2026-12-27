use std::io;
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::thread;
use std::time::Duration;

/// The longest that closing Logsy waits for its threads. They end within
/// milliseconds, unless a file on a share that went away is being read:
/// Windows cannot interrupt that, and it can take minutes.
pub(super) const CLOSING_LIMIT: Duration = Duration::from_secs(3);

/// Runs `shutdown`, and gives up waiting for it after `limit`. Returns whether
/// it ended. If not, its threads end with the program: SQLite rolls back an interrupted workspace
/// transaction when the file is next opened.
pub(super) fn within(
    limit: Duration,
    shutdown: impl FnOnce() + Send + 'static,
) -> io::Result<bool> {
    let (ended, wait) = sync_channel::<()>(1);
    let thread = thread::Builder::new()
        .name("logsy-closing".to_owned())
        .spawn(move || {
            shutdown();
            // Nobody listens any more if it took too long.
            let _ = ended.send(());
        })?;
    match wait.recv_timeout(limit) {
        Ok(()) | Err(RecvTimeoutError::Disconnected) => {
            // A panic was reported by the panic hook already.
            let _ = thread.join();
            Ok(true)
        }
        Err(RecvTimeoutError::Timeout) => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_shutdown_that_ends_is_waited_for() {
        let (done, is_done) = channel();
        let ended = within(Duration::from_secs(10), move || {
            thread::sleep(Duration::from_millis(20));
            let _ = done.send(());
        });
        assert_eq!(ended.ok(), Some(true));
        assert!(is_done.try_recv().is_ok());
    }

    #[test]
    fn one_that_hangs_is_given_up() {
        let (release, released) = channel::<()>();
        let started = Instant::now();
        let ended = within(Duration::from_millis(50), move || {
            let _ = released.recv_timeout(Duration::from_secs(10));
        });
        assert_eq!(ended.ok(), Some(false));
        assert!(started.elapsed() < Duration::from_secs(5));
        drop(release);
    }

    #[test]
    fn one_that_panics_ends() {
        let ended = within(Duration::from_secs(10), || panic!("as the test wants"));
        assert_eq!(ended.ok(), Some(true));
    }
}
