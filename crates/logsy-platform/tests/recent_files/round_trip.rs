use std::ffi::OsString;
use std::fs;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use logsy_platform::{
    MAX_RECENT_FILE_LEN, RecentFiles, RecentFilesLimit, RecentFilesOrigin, load_recent_files,
    save_recent_files,
};

use crate::support::{Folder, limit, loaded, must, paths, used};

#[test]
fn a_saved_list_loads_in_the_same_order() {
    let folder = Folder::new();
    let path = folder.recent();
    let recent = used(
        20,
        &[
            r"C:\Logs\it's = [one] #2.log",
            r"C:\日本語\журнал 😀.log",
            r"\\server\share\app.log",
            r"\\?\C:\very\long\app.log",
        ],
    );
    let saved = must(save_recent_files(&path, &recent));
    assert_eq!((saved.left_out, saved.kept_aside), (0, None));
    assert_eq!(loaded(&path), recent);
    assert_eq!(folder.names(), ["recent.toml"]);
}

#[test]
fn the_file_is_versioned_and_readable() {
    let folder = Folder::new();
    let path = folder.recent();
    must(save_recent_files(
        &path,
        &used(20, &[r"C:\a.log", r"C:\b.log"]),
    ));
    let text = must(fs::read_to_string(&path));
    let expected = "schema_version = 1\n\n[[files]]\npath = \"C:\\\\b.log\"\n\n\
                    [[files]]\npath = \"C:\\\\a.log\"\n";
    assert_eq!(text, expected);
}

#[test]
fn an_empty_list_replaces_what_was_there() {
    let folder = Folder::new();
    let path = folder.recent();
    let mut recent = used(20, &[r"C:\secret-project.log"]);
    must(save_recent_files(&path, &recent));
    recent.clear();
    must(save_recent_files(&path, &recent));
    assert_eq!(loaded(&path), recent);
    assert!(!must(fs::read_to_string(&path)).contains("secret"));
}

#[test]
fn a_smaller_limit_keeps_the_most_recent() {
    let folder = Folder::new();
    let path = folder.recent();
    must(save_recent_files(
        &path,
        &used(20, &[r"C:\a.log", r"C:\b.log", r"C:\c.log"]),
    ));
    let files = load_recent_files(&path, limit(2)).files;
    assert_eq!(paths(&files), [r"C:\c.log", r"C:\b.log"]);
}

#[test]
fn a_missing_file_is_an_empty_list_and_writes_nothing() {
    let folder = Folder::new();
    let loaded = load_recent_files(&folder.recent(), RecentFilesLimit::default());
    assert!(matches!(loaded.origin, RecentFilesOrigin::Missing));
    assert_eq!(loaded.files.iter().count(), 0);
    assert!(folder.names().is_empty());
}

#[test]
fn a_name_that_is_not_unicode_is_listed_but_left_out_of_the_file() {
    let folder = Folder::new();
    let path = folder.recent();
    // An unpaired surrogate: Windows allows it, UTF-8 cannot hold it.
    let mut name: Vec<u16> = r"C:\bad".encode_utf16().collect();
    name.push(0xD800);
    let odd = PathBuf::from(OsString::from_wide(&name));
    let mut recent = used(20, &[r"C:\a.log"]);
    must(recent.used(&odd));
    assert_eq!(recent.iter().next(), Some(odd.as_path()));

    let saved = must(save_recent_files(&path, &recent));

    assert_eq!(saved.left_out, 1);
    assert_eq!(paths(&loaded(&path)), [r"C:\a.log"]);
}

#[test]
fn paths_too_long_for_the_file_are_left_out_so_it_loads_back() {
    let folder = Folder::new();
    let path = folder.recent();
    let mut recent = RecentFiles::new(limit(60));
    for number in 0..60 {
        let long = format!(r"C:\{number}\{}", "long name\\".repeat(3_000));
        must(recent.used(Path::new(&long)));
    }
    let saved = must(save_recent_files(&path, &recent));
    assert!(saved.left_out > 0);
    assert!(must(fs::metadata(&path)).len() <= MAX_RECENT_FILE_LEN as u64);
    let kept = loaded(&path);
    let kept: Vec<_> = kept.iter().collect();
    assert_eq!(kept.len(), 20, "the default limit");
    // The most recent stay.
    assert_eq!(kept, recent.iter().take(20).collect::<Vec<_>>());
}

#[test]
fn a_file_stored_twice_is_listed_once_at_its_first_place() {
    let folder = Folder::new();
    let path = folder.recent();
    let text = "schema_version = 1\n[[files]]\npath = 'C:\\a.log'\n[[files]]\npath = 'C:\\b.log'\n\
                [[files]]\npath = 'c:\\A.log'\n";
    must(fs::write(&path, text));
    assert_eq!(paths(&loaded(&path)), [r"C:\a.log", r"C:\b.log"]);
}
