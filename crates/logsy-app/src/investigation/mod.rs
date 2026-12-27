//! Taking a session into a workspace and back.

mod bookmark_state;
mod restore_source;
mod view_state;

pub(crate) use bookmark_state::marked;
pub use bookmark_state::{restore_bookmarks, saved_bookmarks};
pub use restore_source::restore_source;
pub use view_state::{restored_selection, saved_source_view};
