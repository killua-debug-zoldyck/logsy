//! Positions beyond 4 GiB, in a sparse file that takes no room on the disk.

use std::fs;
use std::io::{Seek, SeekFrom, Write};
use std::process::Command;

use logsy_model::ByteOffset;

use crate::support::{Viewer, must};

const HOLE: u64 = 6 * 1024 * 1024 * 1024;

/// Three short lines, a line of 6 GiB of NUL bytes, and 300 short lines.
fn huge() -> Viewer {
    let viewer = Viewer::new(b"");
    let marked = must(
        Command::new("fsutil")
            .args(["sparse", "setflag"])
            .arg(&viewer.path)
            .output(),
    );
    assert!(marked.status.success(), "fsutil could not mark the file");
    let mut file = must(fs::OpenOptions::new().write(true).open(&viewer.path));
    must(file.write_all(b"one\ntwo\nthree\n"));
    must(file.seek(SeekFrom::Start(HOLE)));
    for line in 1..=300 {
        must(file.write_all(format!("\nlate {line}").as_bytes()));
    }
    must(file.write_all(b"\n"));
    viewer
}

#[test]
fn the_end_of_a_huge_file_is_shown_and_scrolled_exactly() {
    let mut viewer = huge();
    let len = must(viewer.reader.current_len());
    assert!(len > 1 << 32);
    viewer.view.source_grew(len, 0);
    viewer.view.to_end();
    viewer.settle();
    assert_eq!(viewer.shown()[9], "? late 300");
    assert_eq!(viewer.view.fraction(), 1.0);

    // One row at a time: a 32-bit float counts steps of 512 bytes here.
    for back in 1..=120 {
        viewer.view.scroll_rows(-1);
        viewer.settle();
        assert_eq!(viewer.shown()[9], format!("? late {}", 300 - back));
    }
    let top = viewer.view.top().offset;
    assert!(top.get() > 1 << 32);
    viewer.view.scroll_rows(1);
    viewer.settle();
    assert_eq!(viewer.view.top().offset.get(), top.get() + 9);

    viewer.view.to_offset(ByteOffset::new(top.get() + 4));
    viewer.settle();
    assert_eq!(viewer.view.top().offset, top, "inside the same line");
}
