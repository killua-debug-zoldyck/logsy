//! What a panic writes to standard error: where it happened, never
//! its message.
//!
//! A message can quote log text: a `str` slice that is not on a character
//! boundary quotes up to 256 characters of its string, and other messages
//! may format a value read from a log. Panics in workers are caught and
//! shown in the window, so standard error would be the only place such
//! text goes, and diagnostics must not hold it by default. Rust's own hook
//! would also print a backtrace when `RUST_BACKTRACE` is set; this one does
//! not.

use std::panic::{self, PanicHookInfo};

/// Replaces the panic hook of the whole process with one that names the
/// thread and the place in the source, and leaves the message out. Call it
/// once, before any thread starts.
pub fn install_quiet_panic_hook() {
    panic::set_hook(Box::new(|info| eprintln!("{}", report(info))));
}

fn report(info: &PanicHookInfo<'_>) -> String {
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("unnamed");
    let place = info.location().map_or_else(String::new, |at| {
        format!(" at {}:{}:{}", at.file(), at.line(), at.column())
    });
    format!(
        "logsy: internal error in thread '{name}'{place}; its message is left out because it \
         can hold log text"
    )
}
