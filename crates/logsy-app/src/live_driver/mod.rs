//! The one thread that keeps every open source up to date.

mod command;
mod driver;
mod driver_thread;
mod folder_watches;
mod source_now;

pub use driver::{COMMAND_QUEUE_CAPACITY, LiveDriver, LiveDriverStopped};
pub use folder_watches::MAX_WATCHED_FOLDERS;
pub use source_now::SourceNow;
