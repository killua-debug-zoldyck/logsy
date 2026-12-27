//! Line indexes across file generations: a followed source's index
//! is reset when the source is truncated, rotated or replaced, and nothing
//! can query or extend it with a generation that is no longer current.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use logsy_index::{FollowedIndex, IndexError, LineLookup};
use logsy_io::{EncodingChoice, FollowEvent, FollowedSource, ReadLimits};
use logsy_model::FileGeneration;

use crate::support::{TempDir, interval, must, scanner, utf8};

/// Feeds every follow event into `index` until the source is idle.
fn follow(source: &mut FollowedSource, index: &mut FollowedIndex) {
    for _ in 0..1000 {
        match must(source.poll(), "poll") {
            FollowEvent::Appended {
                generation, bytes, ..
            } => must(index.append(generation, bytes), "index"),
            FollowEvent::Reset {
                generation,
                encoding,
                ..
            } => must(index.reset(generation, encoding), "reset"),
            FollowEvent::Idle { .. } | FollowEvent::Missing => return,
        }
    }
    panic!("source never became idle");
}

fn truncate_and_write(path: &Path, bytes: &[u8]) {
    let mut file = must(OpenOptions::new().write(true).open(path), "open");
    must(file.set_len(0), "truncate");
    must(file.write_all(bytes), "write");
}

fn line_text(source: &FollowedSource, index: &FollowedIndex, line: u64) -> String {
    let generation = source.generation();
    let current = must(index.index(generation), "current index");
    let lookup = LineLookup::new(current, source.reader());
    let mut scanner = scanner();
    let span = must(
        must(lookup.line_span(&mut scanner, line), "span").ok_or("no such line"),
        "line exists",
    );
    let mut bytes = Vec::new();
    must(source.reader().read_span(span, &mut bytes), "read");
    must(String::from_utf8(bytes), "utf-8")
}

#[test]
fn a_truncated_source_is_indexed_afresh_and_the_old_generation_is_rejected() {
    let dir = TempDir::new("generation-truncate");
    let path = dir.file("app.log", b"old 1\nold 2\nold 3\n");
    let mut source = must(
        FollowedSource::open(&path, EncodingChoice::Detect, ReadLimits::default()),
        "follow",
    );
    let mut index = FollowedIndex::new(source.generation(), interval(2), source.encoding());
    follow(&mut source, &mut index);
    assert_eq!(
        must(index.index(FileGeneration::FIRST), "index").line_count(),
        3
    );

    truncate_and_write(&path, b"new 1\n");
    follow(&mut source, &mut index);

    let second = FileGeneration::from_raw(1);
    assert_eq!(index.generation(), second);
    assert_eq!(must(index.index(second), "index").line_count(), 1);
    assert_eq!(line_text(&source, &index, 1), "new 1");
    assert!(matches!(
        index.index(FileGeneration::FIRST),
        Err(IndexError::StaleGeneration { requested, current })
            if requested == FileGeneration::FIRST && current == second
    ));
    assert!(matches!(
        index.append(FileGeneration::FIRST, b"late bytes of the old file\n"),
        Err(IndexError::StaleGeneration { .. })
    ));
    assert_eq!(must(index.index(second), "index").line_count(), 1);
}

#[test]
fn a_rotated_source_keeps_the_old_lines_until_the_switch_then_indexes_the_new_file() {
    let dir = TempDir::new("generation-rotate");
    let path = dir.file("app.log", b"a\nb\n");
    let mut source = must(
        FollowedSource::open(&path, EncodingChoice::Detect, ReadLimits::default()),
        "follow",
    );
    let mut index = FollowedIndex::new(source.generation(), interval(1), source.encoding());
    follow(&mut source, &mut index);

    {
        let mut writer = must(OpenOptions::new().append(true).open(&path), "writer");
        must(writer.write_all(b"c\n"), "last old line");
    }
    must(
        std::fs::rename(&path, path.with_file_name("app.log.1")),
        "rotate",
    );
    must(std::fs::write(&path, b"x\ny\n"), "new file");

    // The old file's last line arrives in generation 0 before the switch.
    match must(source.poll(), "poll") {
        FollowEvent::Appended {
            generation, bytes, ..
        } => {
            assert_eq!(
                (generation, bytes),
                (FileGeneration::FIRST, b"c\n".as_slice())
            );
            must(index.append(generation, bytes), "index");
        }
        other => panic!("expected the old file's last line, got {other:?}"),
    }
    assert_eq!(
        must(index.index(FileGeneration::FIRST), "index").line_count(),
        3
    );
    follow(&mut source, &mut index);

    let second = FileGeneration::from_raw(1);
    assert_eq!(must(index.index(second), "index").line_count(), 2);
    assert_eq!(line_text(&source, &index, 2), "y");
    assert!(index.index(FileGeneration::FIRST).is_err());
}

#[test]
fn a_reset_must_move_to_a_later_generation() {
    let mut index = FollowedIndex::new(FileGeneration::from_raw(2), interval(4), utf8());

    assert!(matches!(
        index.reset(FileGeneration::from_raw(2), utf8()),
        Err(IndexError::StaleGeneration { .. })
    ));
    assert!(matches!(
        index.reset(FileGeneration::from_raw(1), utf8()),
        Err(IndexError::StaleGeneration { .. })
    ));
    must(
        index.append(FileGeneration::from_raw(2), b"kept\n"),
        "append",
    );
    must(index.reset(FileGeneration::from_raw(3), utf8()), "reset");
    assert_eq!(
        must(index.index(FileGeneration::from_raw(3)), "index").line_count(),
        0
    );
    let message = IndexError::StaleGeneration {
        requested: FileGeneration::from_raw(2),
        current: FileGeneration::from_raw(3),
    }
    .to_string();
    assert!(message.contains("generation"), "{message}");
}
