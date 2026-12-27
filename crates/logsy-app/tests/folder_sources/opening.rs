use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use logsy_io::SourceEncoding;
use logsy_model::ByteOffset;
use logsy_platform::WalkOptions;

use crate::support::{Folder, must, names, open, options};

#[test]
fn each_matching_file_becomes_a_readable_source() {
    let folder = Folder::new();
    folder.file("b.log", b"second\n");
    folder.file("a.log", b"first\n");
    folder.file("notes.txt", b"not a log\n");

    let opened = open(&folder, &options(&["*.log"], false, 100));

    assert_eq!(names(&folder, &opened), ["a.log", "b.log"]);
    let mut bytes = [0; 6];
    let read = must(
        opened.sources[1]
            .reader
            .read_at(ByteOffset::new(0), &mut bytes),
    );
    assert_eq!(&bytes[..read], b"second");
    assert!(opened.skipped.is_empty(), "{:?}", opened.skipped);
    assert_eq!(opened.files_over_limit, 0);
}

#[test]
fn the_default_options_open_every_file_of_the_folder_itself_only() {
    let folder = Folder::new();
    folder.file("app.log", b"");
    folder.file("notes.txt", b"");
    folder.file("nested/deep.log", b"");

    let opened = open(&folder, &WalkOptions::default());

    assert_eq!(names(&folder, &opened), ["app.log", "notes.txt"]);
}

#[test]
fn recursion_is_opt_in() {
    let folder = Folder::new();
    folder.file("app.log", b"");
    folder.file("nested/deep.log", b"");

    let opened = open(&folder, &options(&["*.log"], true, 100));

    assert_eq!(names(&folder, &opened), ["app.log", "nested/deep.log"]);
}

#[test]
fn each_source_has_its_own_detected_encoding() {
    let folder = Folder::new();
    folder.file("a.log", b"plain\n");
    folder.file("b.log", b"\xFF\xFEw\0\n\0");
    folder.file("c.log", b"");

    let opened = open(&folder, &options(&[], false, 100));

    let encodings: Vec<_> = opened
        .sources
        .iter()
        .map(|source| source.encoding.encoding)
        .collect();
    assert_eq!(
        encodings,
        [
            SourceEncoding::Utf8,
            SourceEncoding::Utf16Le,
            SourceEncoding::Utf8
        ]
    );
}

#[test]
fn sources_are_independent_and_never_block_their_writer() {
    let folder = Folder::new();
    let first = folder.file("a.log", b"one\n");
    let second = folder.file("b.log", b"one\n");

    let mut opened = open(&folder, &options(&[], false, 100));

    let mut writer = must(OpenOptions::new().append(true).open(&first));
    must(writer.write_all(b"two\n"));
    assert_eq!(must(opened.sources[0].reader.current_len()), 8);
    assert_eq!(must(opened.sources[1].reader.current_len()), 4);
    must(fs::remove_file(&second));
    // Closing one source leaves the other open.
    opened.sources.remove(1);
    let mut bytes = [0; 8];
    assert_eq!(
        must(
            opened.sources[0]
                .reader
                .read_at(ByteOffset::new(0), &mut bytes)
        ),
        8
    );
    assert_eq!(&bytes, b"one\ntwo\n");
}

#[test]
fn files_beyond_the_limit_are_counted() {
    let folder = Folder::new();
    for name in ["a.log", "b.log", "c.log", "d.log", "e.txt"] {
        folder.file(name, b"");
    }

    let opened = open(&folder, &options(&["*.log"], false, 3));

    assert_eq!(names(&folder, &opened), ["a.log", "b.log", "c.log"]);
    assert_eq!(opened.files_over_limit, 1, "e.txt does not match");
}

#[test]
fn a_path_longer_than_max_path_is_opened() {
    let folder = Folder::new();
    let deep: PathBuf = (0..12)
        .map(|level| format!("folder-with-a-long-name-{level:02}"))
        .collect();
    let file = folder.file(deep.join("deep.log"), b"deep\n");
    assert!(file.as_os_str().len() > 300, "the test path is long");

    let opened = open(&folder, &options(&["*.log"], true, 100));

    assert_eq!(opened.sources.len(), 1);
    assert_eq!(must(opened.sources[0].reader.current_len()), 5);
}
