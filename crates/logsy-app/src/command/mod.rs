//! The commands of the window, whatever runs them (a menu, a key), and when
//! each one can run. The keys and the menus that show them are in `ui`.

mod action;
mod availability;

pub use action::Action;
pub use availability::{CommandState, unavailable};
