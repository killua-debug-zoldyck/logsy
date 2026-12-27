//! A growing source as a view follows it, pauses and resumes.

mod follow_view;
mod follow_view_error;
mod live_source_state;

pub use follow_view::{Availability, FollowView, LatestLine, ScrollAnchor};
pub use follow_view_error::FollowViewError;
pub use live_source_state::{LiveSource, LiveSourceError};
