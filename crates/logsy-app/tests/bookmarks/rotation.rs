//! A bookmark on a real file that rotates while it is followed.

use std::fs;
use std::ops::ControlFlow;

use logsy_app::{Bookmark, Bookmarks};
use logsy_index::{CheckpointInterval, LineIndex, LineLookup, LineScanner, build_index};
use logsy_io::{
    EncodingChoice, FollowEvent, FollowedSource, PositionedReader, ReadLimits,
    detect_source_encoding,
};

use crate::support::{A, listed, must};

#[test]
fn a_rotation_flags_the_bookmark_and_keeps_its_old_position() {
    let folder = std::env::temp_dir().join(format!("logsy-app-bookmarks-{}", std::process::id()));
    must(fs::create_dir(&folder));
    let path = folder.join("app.log");
    must(fs::write(&path, "first\nsecond\nthird\n"));

    let mut followed = must(FollowedSource::open(
        &path,
        EncodingChoice::Detect,
        ReadLimits::default(),
    ));
    let mut bookmarks = Bookmarks::default();
    must(bookmarks.open_source(A, followed.generation()));
    while matches!(must(followed.poll()), FollowEvent::Appended { .. }) {}

    let position = Bookmark {
        source: A,
        generation: followed.generation(),
        line: 2,
        offset: must(line_start(&path, 2).ok_or("line 2")),
    };
    assert_eq!(position.offset.get(), 6);
    must(bookmarks.toggle(position));

    must(fs::rename(&path, folder.join("app.log.1")));
    must(fs::write(&path, "a much longer first line\nother\n"));
    let mut resets = 0;
    for _ in 0..10 {
        if let FollowEvent::Reset { generation, .. } = must(followed.poll()) {
            must(bookmarks.generation_changed(A, generation));
            resets += 1;
        }
    }

    assert_eq!(resets, 1);
    assert_eq!(listed(&bookmarks), [(position, true)]);
    assert_eq!(bookmarks.next_after(A, 0), None);
    drop(followed);
    let _ = fs::remove_dir_all(&folder);
}

fn line_start(path: &std::path::Path, line: u64) -> Option<logsy_model::ByteOffset> {
    let reader = must(PositionedReader::open(path, ReadLimits::default()));
    let encoding = must(detect_source_encoding(&reader, EncodingChoice::Detect));
    let mut index = LineIndex::new(CheckpointInterval::default(), encoding);
    must(build_index(&reader, &mut index, 1024, |_| {
        ControlFlow::Continue(())
    }));
    let mut scanner = must(LineScanner::new(1024));
    must(LineLookup::new(&index, &reader).line_start(&mut scanner, line))
}
