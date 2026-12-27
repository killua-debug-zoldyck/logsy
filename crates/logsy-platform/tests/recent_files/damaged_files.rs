use std::fs;

use logsy_platform::{MAX_RECENT_FILE_LEN, MAX_RECENT_FILES_CEILING, save_recent_files};

use crate::support::{Folder, loaded, must, unusable, used};

/// Contents no list of this version can have, with a word of the message
/// each must give.
fn damaged() -> Vec<(Vec<u8>, &'static str)> {
    let file = "[[files]]\npath = 'C:\\a.log'\n";
    let too_many = file.repeat(MAX_RECENT_FILES_CEILING + 1);
    let one = |rest: &str| format!("schema_version = 1\n{rest}").into_bytes();
    vec![
        (b"".to_vec(), "schema_version"),
        (one("[[files"), "TOML"),
        (b"\0\0\0\0".to_vec(), "TOML"),
        (one("# \u{0}"), "TOML"),
        (b"schema_version = 1\n# \xFF\n".to_vec(), "UTF-8"),
        (b"schema_version = 2\n[[documents]]\n".to_vec(), "newer"),
        (one("[[files]]\npath = 'C:\\a.log'\nsize = 1\n"), "size"),
        (one("[[files]]\n"), "missing"),
        (one("[[files]]\npath = 1\n"), "string"),
        (one("[[files]]\npath = 'a.log'\n"), "full path"),
        (one("[[files]]\npath = ''\n"), "full path"),
        (one("[[files]]\npath = \"C:\\\\a\\u0000b\"\n"), "full path"),
        (one(&too_many), "at most"),
        (vec![b'#'; MAX_RECENT_FILE_LEN + 1], "limit"),
    ]
}

#[test]
fn a_damaged_file_gives_an_empty_list_and_the_reason_and_is_not_touched() {
    let folder = Folder::new();
    let path = folder.recent();
    for (contents, word) in damaged() {
        must(fs::write(&path, &contents));
        let message = unusable(&path).to_string();
        assert!(message.contains(word), "{word:?} not in {message}");
        assert!(message.contains("recent.toml"), "{message}");
        assert_eq!(must(fs::read(&path)), contents);
        assert_eq!(folder.names(), ["recent.toml"]);
    }
}

#[test]
fn saving_over_a_damaged_file_keeps_it_aside_first() {
    let folder = Folder::new();
    let path = folder.recent();
    let recent = used(20, &[r"C:\a.log"]);
    for (index, (contents, _)) in damaged().into_iter().enumerate() {
        must(fs::write(&path, &contents));
        let saved = must(save_recent_files(&path, &recent));
        let kept = folder.0.join(format!("recent.toml.corrupt-{}", index + 1));
        assert_eq!(saved.kept_aside.as_deref(), Some(kept.as_path()));
        assert_eq!(must(fs::read(&kept)), contents);
        assert_eq!(loaded(&path), recent);
    }
}

#[test]
fn a_file_that_cannot_be_read_is_never_replaced() {
    let folder = Folder::new();
    let path = folder.recent();
    let before = used(20, &[r"C:\a.log"]);
    must(save_recent_files(&path, &before));
    let lock = {
        use std::os::windows::fs::OpenOptionsExt;
        must(fs::OpenOptions::new().read(true).share_mode(0).open(&path))
    };
    let message = unusable(&path).to_string();
    assert!(message.contains("could not read"), "{message}");
    assert!(save_recent_files(&path, &used(20, &[r"C:\b.log"])).is_err());
    drop(lock);
    assert_eq!(loaded(&path), before);
    assert_eq!(folder.names(), ["recent.toml"]);
}
