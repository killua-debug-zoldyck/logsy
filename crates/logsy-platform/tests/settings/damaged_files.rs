use std::fs;

use logsy_platform::{MAX_SETTINGS_LEN, Settings, SettingsOrigin, load_settings, save_settings};

use crate::support::{DenyReading, Folder, every_preference, must, unusable};

/// Contents no settings file of this version can have, with a word of the
/// message each must give.
fn damaged() -> Vec<(Vec<u8>, &'static str)> {
    vec![
        (b"".to_vec(), "schema_version"),
        (b"schema_version = 1\n[sear".to_vec(), "TOML"),
        (b"\0\0\0\0\0\0\0\0".to_vec(), "TOML"),
        (b"schema_version = 1\n# \xFF\xFE\n".to_vec(), "UTF-8"),
        (b"schema_version = 3\nbrand_new = 1\n".to_vec(), "newer"),
        (b"schema_version = 1\ncolour = 1\n".to_vec(), "colour"),
        (
            b"schema_version = 1\n[search]\nresult_cpa = 1\n".to_vec(),
            "result_cpa",
        ),
        (
            b"schema_version = 1\n[search]\nresult_cap = \"9\"\n".to_vec(),
            "integer",
        ),
        (vec![b'#'; MAX_SETTINGS_LEN + 1], "limit"),
    ]
}

#[test]
fn a_missing_file_gives_the_defaults_and_says_so() {
    let folder = Folder::new();
    let loaded = load_settings(&folder.settings());
    assert_eq!(loaded.settings, Settings::default());
    assert!(matches!(loaded.origin, SettingsOrigin::Missing));
    assert!(folder.names().is_empty(), "loading writes nothing");
}

#[test]
fn a_damaged_file_gives_the_defaults_and_the_reason_and_is_not_touched() {
    let folder = Folder::new();
    let path = folder.settings();
    for (contents, word) in damaged() {
        must(fs::write(&path, &contents));
        let message = unusable(&path).to_string();
        assert!(message.contains(word), "{word:?} not in {message}");
        assert_eq!(must(fs::read(&path)), contents);
        assert_eq!(folder.names(), ["settings.toml"]);
    }
}

#[test]
fn saving_over_a_damaged_file_keeps_it_aside_first() {
    let folder = Folder::new();
    let path = folder.settings();
    let settings = every_preference(3);
    for (index, (contents, _)) in damaged().into_iter().enumerate() {
        must(fs::write(&path, &contents));

        let saved = must(save_settings(&path, &settings));

        let kept = folder
            .0
            .join(format!("settings.toml.corrupt-{}", index + 1));
        assert_eq!(saved.kept_aside, Some(kept.clone()));
        assert_eq!(must(fs::read(&kept)), contents, "kept byte for byte");
        assert_eq!(load_settings(&path).settings, settings);
    }
    // Earlier kept files were not overwritten.
    assert_eq!(folder.names().len(), 1 + damaged().len());
    assert_eq!(
        must(fs::read(folder.0.join("settings.toml.corrupt-1"))),
        b""
    );
}

#[test]
fn saving_over_a_usable_file_keeps_nothing_aside() {
    let folder = Folder::new();
    let path = folder.settings();
    must(save_settings(&path, &every_preference(1)));
    let saved = must(save_settings(&path, &every_preference(2)));
    assert_eq!(saved.kept_aside, None);
    assert_eq!(folder.names(), ["settings.toml"]);
}

#[test]
fn a_file_that_cannot_be_read_is_never_replaced() {
    let folder = Folder::new();
    let path = folder.settings();
    must(save_settings(&path, &every_preference(1)));
    let deny = DenyReading::new(&path);

    let message = unusable(&path).to_string();
    assert!(message.contains("could not read"), "{message}");
    // It may hold the user's preferences: they must not be lost.
    assert!(save_settings(&path, &every_preference(2)).is_err());

    drop(deny);
    assert_eq!(load_settings(&path).settings, every_preference(1));
    assert_eq!(folder.names(), ["settings.toml"]);
}

#[test]
fn a_path_that_is_a_folder_is_reported_and_never_replaced() {
    let folder = Folder::new();
    let path = folder.settings();
    must(fs::create_dir(&path));
    must(fs::write(path.join("inside.txt"), "keep"));

    let message = unusable(&path).to_string();
    assert!(message.contains("settings.toml"), "{message}");
    assert!(save_settings(&path, &Settings::default()).is_err());

    assert_eq!(must(fs::read_to_string(path.join("inside.txt"))), "keep");
    assert_eq!(folder.names(), ["settings.toml"]);
}
