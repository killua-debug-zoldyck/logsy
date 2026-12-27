//! The executable itself, as far as it runs without a window.

use std::fs;
use std::process::{Command, Output};

use crate::support::must;

const LOGSY: &str = env!("CARGO_BIN_EXE_logsy");

fn logsy(arguments: &[&str]) -> Output {
    must(Command::new(LOGSY).args(arguments).output())
}

#[test]
fn help_goes_to_the_output_and_succeeds() {
    let output = logsy(&["--help"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Usage: logsy"));
}

#[test]
fn a_wrong_argument_fails_with_a_message_that_names_it() {
    let output = logsy(&["--no-such-option"]);
    assert!(!output.status.success());
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains("--no-such-option"), "{message}");
}

#[test]
fn the_executable_needs_no_visual_c_redistributable() {
    let bytes = must(fs::read(LOGSY)).to_ascii_lowercase();
    let imports = |library: &[u8]| bytes.windows(library.len()).any(|window| window == library);
    // The search itself works: every program for Windows imports this one.
    assert!(imports(b"kernel32.dll"));
    assert!(!imports(b"vcruntime140.dll"));
}

/// The brand icon (`assets/brand/icon/logsy.ico`) is compiled into the
/// executable, so Explorer, the Start menu and a pinned taskbar button show
/// it. The resource compiler copies each frame of the icon file unchanged,
/// so the largest frame's bytes are found in the executable.
#[test]
fn the_executable_carries_the_brand_icon() {
    let icon = include_bytes!("../../../../assets/brand/icon/logsy.ico");
    let frame = largest_icon_frame(icon);
    let bytes = must(fs::read(LOGSY));
    assert!(
        bytes.windows(frame.len()).any(|window| window == frame),
        "the {} bytes of the icon's largest frame are not in logsy.exe",
        frame.len()
    );
}

/// The bytes of the largest frame of an ICO file: a 6-byte header, then a
/// 16-byte entry per frame with its size at 8 and its offset at 12.
fn largest_icon_frame(icon: &[u8]) -> &[u8] {
    let word = |at: usize| u16::from_le_bytes([icon[at], icon[at + 1]]);
    let long = |at: usize| u32::from_le_bytes([icon[at], icon[at + 1], icon[at + 2], icon[at + 3]]);
    let frames = usize::from(word(4));
    assert!(frames > 0, "the icon file has no frame");
    let (size, offset) = (0..frames)
        .map(|frame| 6 + frame * 16)
        .map(|entry| (long(entry + 8) as usize, long(entry + 12) as usize))
        .max_by_key(|&(size, _)| size)
        .unwrap_or((0, 0));
    &icon[offset..offset + size]
}
