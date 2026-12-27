//! Follows Windows High Contrast while the window is open (ADR 0023).
//!
//! eframe passes no `WM_SETTINGCHANGE` on, so the setting is read again on a
//! thread of its own. It asks for a frame only when the answer changes: an
//! unchanged window still draws nothing.

use std::io;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use logsy_platform::ContrastColours;

use crate::UpdateSignal;

/// How often the setting is read after the start: a theme switched while
/// Logsy runs is followed within this time. Provisional (ADR 0023); a read
/// costs two system calls.
pub const CONTRAST_CHECK_INTERVAL: Duration = Duration::from_secs(1);

/// Whether High Contrast is on, and the colours of its theme, as last read.
///
/// Dropping it stops its thread and waits for it, which is at most one read.
pub struct ContrastWatch {
    colours: Arc<Mutex<Option<ContrastColours>>>,
    /// Dropped to stop the thread.
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl ContrastWatch {
    /// Reads the setting with `read` now, then every `every` on a thread of
    /// its own, and reports each change to `signal`. A failed read is
    /// reported once on standard error and keeps the colours in use; before
    /// the first answer they are those of the design.
    ///
    /// # Errors
    ///
    /// Returns the error if the thread cannot be started.
    pub fn start(
        mut read: impl FnMut() -> io::Result<Option<ContrastColours>> + Send + 'static,
        every: Duration,
        signal: Arc<UpdateSignal>,
    ) -> io::Result<Self> {
        let mut reader = Reader::default();
        let first = reader.read(&mut read).flatten();
        let colours = Arc::new(Mutex::new(first));
        let shared = Arc::clone(&colours);
        let (stop, stopped) = mpsc::channel::<()>();
        let thread = thread::Builder::new()
            .name("logsy-contrast".to_owned())
            .spawn(move || {
                let mut last = first;
                // Only a dropped sender ends the wait early: nothing is sent.
                while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(every) {
                    let Some(now) = reader.read(&mut read) else {
                        continue;
                    };
                    if now != last {
                        last = now;
                        *shared.lock().unwrap_or_else(PoisonError::into_inner) = now;
                        signal.updated();
                    }
                }
            })?;
        Ok(Self {
            colours,
            stop: Some(stop),
            thread: Some(thread),
        })
    }

    /// The colours of the contrast theme, or `None` while High Contrast is
    /// off.
    pub fn colours(&self) -> Option<ContrastColours> {
        *self.colours.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for ContrastWatch {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            eprintln!("logsy: the thread that follows High Contrast failed");
        }
    }
}

/// Reads the setting and says once that it cannot, until it can again.
#[derive(Default)]
struct Reader {
    has_failed: bool,
}

impl Reader {
    /// The setting, or `None` if it could not be read.
    fn read(
        &mut self,
        read: &mut impl FnMut() -> io::Result<Option<ContrastColours>>,
    ) -> Option<Option<ContrastColours>> {
        match read() {
            Ok(colours) => {
                self.has_failed = false;
                Some(colours)
            }
            Err(error) => {
                if !self.has_failed {
                    eprintln!("logsy: {}", read_failed(&error));
                }
                self.has_failed = true;
                None
            }
        }
    }
}

fn read_failed(error: &io::Error) -> String {
    format!("cannot read whether High Contrast is on, so the colours stay as they are: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_read_says_what_and_why() {
        let text = read_failed(&io::Error::other("access denied"));
        assert_eq!(
            text,
            "cannot read whether High Contrast is on, so the colours stay as they are: \
             access denied"
        );
    }

    #[test]
    fn a_failure_is_said_once_until_a_read_succeeds() {
        let mut reader = Reader::default();
        let mut failing = || Err(io::Error::other("no"));
        assert_eq!(reader.read(&mut failing), None);
        assert!(reader.has_failed);
        let mut working = || Ok(None);
        assert_eq!(reader.read(&mut working), Some(None));
        assert!(!reader.has_failed);
    }
}
