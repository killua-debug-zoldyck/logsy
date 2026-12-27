//! Finding the files of a folder to open or search: masks,
//! exclusions, recursion, long paths, inaccessible folders and reparse
//! points.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_model::CancellationToken;
use logsy_platform::{
    DEFAULT_MAX_WALK_FILES, FileMask, MAX_WALK_FILES, OpenFailure, SkipReason, WalkError,
    WalkListing, WalkOptions, walk_directory, walk_directory_reporting,
};

/// The well-known SID of the Everyone group, for `icacls`.
const EVERYONE: &str = "*S-1-1-0";

fn must<T, E: std::fmt::Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-platform-walk-{}-{name}-{unique}",
            std::process::id()
        ));
        must(fs::create_dir_all(&path), "create temp dir");
        Self(path)
    }

    /// Creates `relative` (with its folders) holding a few bytes.
    fn file(&self, relative: &str) -> PathBuf {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            must(fs::create_dir_all(parent), "create folders");
        }
        must(fs::write(&path, b"line\n"), "write file");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn masks(patterns: &[&str]) -> Vec<FileMask> {
    patterns
        .iter()
        .map(|pattern| must(FileMask::new(pattern), "mask"))
        .collect()
}

fn options(include: &[&str], exclude: &[&str], recursive: bool) -> WalkOptions {
    must(
        WalkOptions::new(
            masks(include),
            masks(exclude),
            recursive,
            DEFAULT_MAX_WALK_FILES,
        ),
        "options",
    )
}

/// Walks without cancelling.
fn walk(root: &Path, options: &WalkOptions) -> Result<WalkListing, WalkError> {
    walk_directory(root, options, &CancellationToken::new())
}

/// The found files relative to `root`, with `/` separators.
fn relative(root: &Path, files: &[PathBuf]) -> Vec<String> {
    files
        .iter()
        .map(|file| {
            must(file.strip_prefix(root), "under root")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect()
}

fn layout() -> TempDir {
    let dir = TempDir::new("layout");
    for file in [
        "app.log",
        "App.LOG.1",
        "notes.txt",
        "b/server.log",
        "b/server.log.gz",
        "b/deep/inner.log",
        "archive/old.log",
    ] {
        dir.file(file);
    }
    dir
}

#[test]
fn masks_match_names_case_insensitively_with_star_and_question_mark() {
    let mask = must(FileMask::new("*.log"), "mask");
    assert!(mask.matches("app.log"));
    assert!(mask.matches("APP.LOG"));
    assert!(mask.matches(".log"));
    assert!(!mask.matches("app.log.1"));
    let mask = must(FileMask::new("app?.log*"), "mask");
    assert!(mask.matches("app1.log"));
    assert!(mask.matches("APPx.LOG.2"));
    assert!(!mask.matches("app.log"));
    assert!(!mask.matches("app12.log"));
    assert!(must(FileMask::new("ä*"), "mask").matches("Äpfel.log"));
}

#[test]
fn masks_must_be_file_names() {
    for pattern in ["", "logs\\*.log", "logs/*.log"] {
        assert!(
            matches!(FileMask::new(pattern), Err(WalkError::InvalidMask { .. })),
            "{pattern:?}"
        );
    }
}

#[test]
fn a_flat_walk_finds_matching_files_of_the_folder_only() {
    let dir = layout();

    let listing = must(walk(&dir.0, &options(&["*.log*"], &[], false)), "walk");

    assert_eq!(
        relative(&dir.0, &listing.files),
        vec!["App.LOG.1", "app.log"]
    );
    assert!(listing.skipped.is_empty());
    assert_eq!(listing.files_over_limit, 0);
    assert!(!listing.cancelled);
}

#[test]
fn a_recursive_walk_applies_masks_and_exclusions_in_sorted_order() {
    let dir = layout();

    let listing = must(
        walk(&dir.0, &options(&["*.log"], &["archive", "*.gz"], true)),
        "walk",
    );

    assert_eq!(
        relative(&dir.0, &listing.files),
        vec!["app.log", "b/deep/inner.log", "b/server.log"]
    );
}

#[test]
fn exclusion_wins_over_inclusion_and_no_include_means_every_file() {
    let dir = layout();

    let listing = must(walk(&dir.0, &options(&[], &["*.log"], true)), "walk");

    assert_eq!(
        relative(&dir.0, &listing.files),
        vec!["App.LOG.1", "b/server.log.gz", "notes.txt"]
    );
}

#[test]
fn files_beyond_the_limit_are_counted_not_returned() {
    let dir = layout();
    let limited = must(WalkOptions::new(Vec::new(), Vec::new(), true, 2), "options");

    let listing = must(walk(&dir.0, &limited), "walk");

    assert_eq!(listing.files.len(), 2);
    assert_eq!(
        relative(&dir.0, &listing.files),
        vec!["App.LOG.1", "app.log"]
    );
    assert_eq!(listing.files_over_limit, 5, "never cut silently");
    assert!(matches!(
        WalkOptions::new(Vec::new(), Vec::new(), true, 0),
        Err(WalkError::InvalidMaxFiles { .. })
    ));
    assert!(matches!(
        WalkOptions::new(Vec::new(), Vec::new(), true, MAX_WALK_FILES + 1),
        Err(WalkError::InvalidMaxFiles { .. })
    ));
}

#[test]
fn only_matching_files_count_beyond_the_limit() {
    let dir = layout();
    let limited = must(
        WalkOptions::new(masks(&["*.log"]), masks(&["archive"]), true, 1),
        "options",
    );

    let listing = must(walk(&dir.0, &limited), "walk");

    assert_eq!(relative(&dir.0, &listing.files), vec!["app.log"]);
    // Not notes.txt, b/server.log.gz or anything in archive.
    assert_eq!(listing.files_over_limit, 2);
}

#[test]
fn the_default_options_take_every_file_of_the_folder_itself() {
    let dir = layout();

    let listing = must(walk(&dir.0, &WalkOptions::default()), "walk");

    assert_eq!(
        relative(&dir.0, &listing.files),
        vec!["App.LOG.1", "app.log", "notes.txt"]
    );
    assert_eq!(
        WalkOptions::default(),
        must(
            WalkOptions::new(Vec::new(), Vec::new(), false, DEFAULT_MAX_WALK_FILES),
            "options"
        )
    );
}

#[test]
fn a_cancelled_walk_stops_and_says_so() {
    let dir = layout();
    let cancel = CancellationToken::new();
    cancel.cancel();

    let listing = must(
        walk_directory(&dir.0, &options(&[], &[], true), &cancel),
        "walk",
    );

    assert!(listing.cancelled);
    assert!(listing.files.is_empty());
}

#[test]
fn paths_longer_than_max_path_are_walked() {
    let dir = TempDir::new("long");
    let deep: PathBuf = (0..12)
        .map(|level| format!("folder-with-a-long-name-{level:02}"))
        .collect();
    let file = dir.file(&deep.join("deep.log").to_string_lossy());
    assert!(file.as_os_str().len() > 300, "the test path is long");

    let listing = must(walk(&dir.0, &options(&["*.log"], &[], true)), "walk");

    assert_eq!(listing.files, vec![file]);
}

fn icacls(path: &Path, args: &[&str]) {
    let status = must(
        Command::new("icacls").arg(path).args(args).status(),
        "run icacls",
    );
    assert!(status.success(), "icacls {args:?} failed: {status}");
}

/// Denies everyone the right to list `path` until dropped.
struct DenyListing<'a>(&'a Path);

impl<'a> DenyListing<'a> {
    fn new(path: &'a Path) -> Self {
        icacls(path, &["/deny", &format!("{EVERYONE}:(RD)")]);
        Self(path)
    }
}

impl Drop for DenyListing<'_> {
    fn drop(&mut self) {
        icacls(self.0, &["/remove:d", EVERYONE]);
    }
}

#[test]
fn an_inaccessible_folder_is_skipped_and_reported() {
    let dir = layout();
    let locked = dir.0.join("b");
    let _deny = DenyListing::new(&locked);

    let listing = must(walk(&dir.0, &options(&["*.log"], &[], true)), "walk");

    assert_eq!(
        relative(&dir.0, &listing.files),
        vec!["app.log", "archive/old.log"]
    );
    assert_eq!(listing.skipped.len(), 1);
    assert_eq!(listing.skipped[0].path, locked);
    assert_eq!(listing.skipped[0].reason, SkipReason::AccessDenied);
}

#[test]
fn an_inaccessible_root_is_an_error() {
    let dir = layout();
    let _deny = DenyListing::new(&dir.0);

    let result = walk(&dir.0, &options(&[], &[], true));

    assert!(
        matches!(
            result,
            Err(WalkError::Root {
                reason: OpenFailure::AccessDenied,
                ..
            })
        ),
        "got {result:?}"
    );
}

#[test]
fn a_missing_root_or_a_file_root_is_an_error() {
    let dir = layout();
    assert!(matches!(
        walk(&dir.0.join("absent"), &options(&[], &[], true)),
        Err(WalkError::Root {
            reason: OpenFailure::NotFound,
            ..
        })
    ));
    assert!(matches!(
        walk(&dir.0.join("app.log"), &options(&[], &[], true)),
        Err(WalkError::NotAFolder { .. })
    ));
}

fn junction(link: &Path, target: &Path) {
    let status = must(
        Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .status(),
        "run mklink",
    );
    assert!(status.success(), "mklink /J failed: {status}");
}

#[test]
fn reparse_points_are_skipped_so_walks_cannot_loop_or_escape() {
    let dir = layout();
    let outside = TempDir::new("outside");
    outside.file("secret.log");
    // A junction back to the root would loop; one to another folder would
    // leave the chosen tree.
    let loop_link = dir.0.join("b").join("loop");
    let escape_link = dir.0.join("escape");
    junction(&loop_link, &dir.0);
    junction(&escape_link, &outside.0);

    let listing = must(walk(&dir.0, &options(&["*.log"], &[], true)), "walk");

    assert_eq!(
        relative(&dir.0, &listing.files),
        vec![
            "app.log",
            "archive/old.log",
            "b/deep/inner.log",
            "b/server.log"
        ]
    );
    let mut skipped: Vec<_> = listing
        .skipped
        .iter()
        .map(|entry| (entry.path.clone(), entry.reason))
        .collect();
    skipped.sort();
    let mut expected = vec![
        (loop_link.clone(), SkipReason::ReparsePoint),
        (escape_link.clone(), SkipReason::ReparsePoint),
    ];
    expected.sort();
    assert_eq!(skipped, expected);
    // Remove the junctions before the folders, so cleanup never follows them.
    must(fs::remove_dir(&loop_link), "remove loop junction");
    must(fs::remove_dir(&escape_link), "remove escape junction");
}

#[test]
fn the_files_found_so_far_are_told_after_each_folder() {
    let dir = TempDir::new("reporting");
    for name in ["a/1.log", "a/2.log", "b/3.log", "b/4.txt"] {
        dir.file(name);
    }
    let options = WalkOptions::new(masks(&["*.log"]), Vec::new(), true, 2);
    let mut found = Vec::new();
    let listing = walk_directory_reporting(
        &dir.0,
        &must(options, "options"),
        &CancellationToken::new(),
        |count| found.push(count),
    );
    assert_eq!(must(listing, "walk").files.len(), 2);
    assert_eq!(found, [0, 2, 3], "those beyond the limit count");
}

#[test]
fn options_can_be_limited_further_but_never_to_nothing() {
    let options = |max| {
        must(
            WalkOptions::new(Vec::new(), Vec::new(), false, max),
            "options",
        )
    };
    assert_eq!(options(10).limited_to(4).max_files(), 4);
    assert_eq!(options(3).limited_to(4).max_files(), 3);
    assert_eq!(options(3).limited_to(0).max_files(), 1);
}
