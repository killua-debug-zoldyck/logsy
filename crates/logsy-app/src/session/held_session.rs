use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use logsy_model::CancellationToken;

use super::file_job::{self, FileJob};
use crate::{Progress, Session, SessionConfig, SessionError, UpdateSignal};

/// A hit means that a test forgot to let the session go on.
const DEADLINE: Duration = Duration::from_secs(60);

/// For tests: a session that opens the first file of a folder and then waits
/// until the sender is dropped, so that a test can act in the middle.
pub(crate) fn held_session() -> Result<(Session, Sender<()>), SessionError> {
    let (release, released) = channel::<()>();
    let released = Mutex::new(released);
    let runner = move |job: FileJob, cancel: &CancellationToken, on_progress: &dyn Fn(Progress)| {
        file_job::run(job, cancel, &|progress| {
            on_progress(progress);
            if progress.total.is_some() && progress.completed == 1 {
                let released = released.lock().unwrap_or_else(PoisonError::into_inner);
                let _ = released.recv_timeout(DEADLINE);
            }
        })
    };
    let signal = Arc::new(UpdateSignal::new(|| {}));
    let session = Session::with_runner(SessionConfig::default(), signal, Arc::new(runner))?;
    Ok((session, release))
}
