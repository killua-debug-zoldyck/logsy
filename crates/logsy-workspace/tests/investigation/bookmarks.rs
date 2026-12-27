//! Saved bookmarks and notes.

use std::fs;

use logsy_io::ByteDigest;
use logsy_model::{ByteOffset, ByteSpan, FileGeneration, LineRange};
use logsy_workspace::{
    MAX_ANNOTATION_LEN, SavedBookmark, SavedInvestigation, SavedMark, Workspace, WorkspaceError,
};

use crate::support::{Folder, load, must, plain, position, saved};

fn span(start: u64, end: u64) -> ByteSpan {
    must(ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)))
}

fn line(source: usize, generation: u32, number: u64) -> SavedBookmark {
    SavedBookmark {
        source,
        mark: SavedMark::Line(position(generation, number, number * 100)),
        digest: None,
        rewritten: false,
        annotation: None,
    }
}

fn event(source: usize, generation: u32, number: u64) -> SavedBookmark {
    SavedBookmark {
        mark: SavedMark::Event {
            generation: FileGeneration::from_raw(generation),
            span: span(number * 100, number * 100 + 350),
            lines: must(LineRange::new(number, 4)),
        },
        ..line(source, generation, number)
    }
}

fn investigation(bookmarks: Vec<SavedBookmark>) -> SavedInvestigation {
    SavedInvestigation {
        sources: vec![plain(r"C:\a.log"), plain(r"C:\b.log")],
        bookmarks,
        ..SavedInvestigation::default()
    }
}

/// Bookmarks of every kind, in the order they are kept.
pub fn every_kind() -> Vec<SavedBookmark> {
    vec![
        SavedBookmark {
            rewritten: true,
            annotation: Some("stale\r\nand kept".to_owned()),
            ..line(0, 1, 9)
        },
        SavedBookmark {
            digest: Some(ByteDigest {
                span: span(200, 290),
                value: u64::MAX,
            }),
            ..line(0, 2, 2)
        },
        SavedBookmark {
            digest: Some(ByteDigest {
                span: span(200, 200),
                value: 0,
            }),
            annotation: Some(" \u{0}\t東京 😀 '; DROP TABLE bookmarks; --\u{202e}".to_owned()),
            ..event(0, 2, 2)
        },
        line(0, 2, 3),
        line(1, 0, 1),
    ]
}

#[test]
fn bookmarks_and_notes_come_back_exactly() {
    let folder = Folder::new();
    let original = investigation(every_kind());
    saved(&folder.workspace(), &original);
    assert_eq!(load(&folder.workspace()), original);
}

#[test]
fn saving_without_bookmarks_removes_them() {
    let folder = Folder::new();
    let path = folder.workspace();
    saved(&path, &investigation(every_kind()));
    let mut workspace = must(Workspace::open(&path));
    must(workspace.save_investigation(&investigation(Vec::new())));
    assert!(must(workspace.investigation()).bookmarks.is_empty());
}

#[test]
fn what_could_not_be_read_back_is_refused_with_its_place() {
    let folder = Folder::new();
    let mut workspace = must(Workspace::create(&folder.workspace()));
    let digest = |start, end| {
        Some(ByteDigest {
            span: span(start, end),
            value: 1,
        })
    };
    let long = Some("x".repeat(MAX_ANNOTATION_LEN + 1));
    for (bookmarks, what) in [
        (vec![line(2, 0, 1)], "bookmarks[0].source"),
        (vec![line(0, 0, 0)], "bookmarks[0].first_line"),
        // Out of order, and twice the same.
        (vec![line(0, 0, 2), line(0, 0, 1)], "bookmarks[1]"),
        (vec![line(0, 0, 1), line(0, 0, 1)], "bookmarks[1]"),
        (vec![event(0, 0, 1), line(0, 0, 1)], "bookmarks[1]"),
        (
            vec![SavedBookmark {
                annotation: long,
                ..line(0, 0, 1)
            }],
            "bookmarks[0].annotation",
        ),
        (
            vec![SavedBookmark {
                annotation: Some(String::new()),
                ..line(0, 0, 1)
            }],
            "bookmarks[0].annotation",
        ),
        // A digest of other bytes than the bookmark's.
        (
            vec![SavedBookmark {
                digest: digest(101, 120),
                ..line(0, 0, 1)
            }],
            "bookmarks[0].digest",
        ),
        (
            vec![SavedBookmark {
                digest: digest(100, 451),
                ..event(0, 0, 1)
            }],
            "bookmarks[0].digest",
        ),
        // Each note is allowed, and all of them together are not.
        (
            (1..=4_200)
                .map(|number| SavedBookmark {
                    annotation: Some("x".repeat(MAX_ANNOTATION_LEN)),
                    ..line(0, 0, number)
                })
                .collect(),
            "the investigation",
        ),
    ] {
        let Err(error) = workspace.save_investigation(&investigation(bookmarks)) else {
            panic!("saved: {what}");
        };
        assert!(
            matches!(error, WorkspaceError::InvalidState { .. }),
            "{error}"
        );
        assert!(error.to_string().contains(what), "{what}: {error}");
    }
}

#[test]
fn a_note_is_the_only_text_that_is_stored_of_a_bookmark() {
    let folder = Folder::new();
    let path = folder.workspace();
    saved(&path, &investigation(every_kind()));
    let bytes = must(fs::read(&path));
    let holds = |text: &str| {
        bytes
            .windows(text.len())
            .any(|part| part == text.as_bytes())
    };
    assert!(holds("and kept") && holds("東京"));
}
