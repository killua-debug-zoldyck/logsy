//! Integration tests for reconnecting to sources that become unreachable
//!, built as one test binary so the shared helpers compile once.
//!
//! No SMB share is available to the tests, so disconnection is simulated
//! on local NTFS: an `icacls` deny of read access (the path can no longer
//! be opened, while Logsy's open handle keeps working), and removing a
//! directory junction on the source's path (the path names nothing).
//! Behaviour on a real share, where the handle itself fails, is a manual
//! check (see the PR).

mod follower;
mod monitor;
mod retry_policy;
mod support;
