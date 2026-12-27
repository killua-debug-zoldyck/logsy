//! The parser preview as the window drives it with a `Workbench`, on
//! real files, without a window.

// The helpers of the timeline tests; not all of them are used here.
#[allow(dead_code)]
#[path = "../timeline/support.rs"]
mod support;

mod errors;
mod ranges;
mod records;
mod tasks;
mod viewing;
