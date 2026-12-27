use logsy_model::CancellationToken;

use crate::{FollowEvent, FollowedSource, ReadError};

/// What one [`reconcile`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReconcileOutcome {
    /// Events passed on (appended bytes, resets and missing paths).
    pub events: u32,
    /// Whether new bytes or a new generation were found.
    pub changed: bool,
    /// Whether the read budget ran out before the source was idle; the rest
    /// is read on the next reconcile.
    pub budget_exhausted: bool,
}

/// Brings what Logsy has read of `source` up to date with the file on disk:
/// polls it until it is idle or its path is missing, passing each event to
/// `visit`, but at most `max_polls` times.
///
/// Notifications only say that something may have changed. Reconciling
/// reads what actually changed, so a missed or coalesced notification is
/// caught by the next reconcile, and a spurious one costs one poll.
///
/// # Errors
///
/// Returns the [`ReadError`] of the poll that failed; events before it were
/// passed on.
pub fn reconcile(
    source: &mut FollowedSource,
    max_polls: u32,
    visit: impl FnMut(FollowEvent<'_>),
) -> Result<ReconcileOutcome, ReadError> {
    reconcile_unless(source, max_polls, &CancellationToken::new(), visit)
}

/// [`reconcile`], but polls no further once `cancel` is cancelled. The rest is
/// left for the next reconcile, as if the budget had run out.
pub(crate) fn reconcile_unless(
    source: &mut FollowedSource,
    max_polls: u32,
    cancel: &CancellationToken,
    mut visit: impl FnMut(FollowEvent<'_>),
) -> Result<ReconcileOutcome, ReadError> {
    let mut outcome = ReconcileOutcome {
        events: 0,
        changed: false,
        budget_exhausted: true,
    };
    for _ in 0..max_polls {
        if cancel.is_cancelled() {
            break;
        }
        let event = source.poll()?;
        let done = matches!(event, FollowEvent::Idle { .. } | FollowEvent::Missing);
        match event {
            FollowEvent::Idle { .. } => {}
            FollowEvent::Missing => {
                outcome.events += 1;
                visit(event);
            }
            FollowEvent::Appended { .. } | FollowEvent::Reset { .. } => {
                outcome.events += 1;
                outcome.changed = true;
                visit(event);
            }
        }
        if done {
            outcome.budget_exhausted = false;
            break;
        }
    }
    Ok(outcome)
}
