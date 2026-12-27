use std::fs;
use std::path::Path;

use log_gen::{GeneratorConfig, ScenarioKind, write_scenario};

use crate::support::{fresh_dir, plain_config};

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("cannot list {}: {error}", dir.display()))
        .map(|entry| {
            entry
                .unwrap_or_else(|error| panic!("bad entry: {error}"))
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

fn first_timestamp(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&bytes[..23]).into_owned()
}

fn last_timestamp(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let line = text.lines().last().unwrap_or_default();
    line[..23].to_owned()
}

#[test]
fn rotation_shifts_files_and_starts_a_new_active_log() {
    let dir = fresh_dir("rotation");
    write_scenario(
        ScenarioKind::Rotation { rotated_files: 2 },
        &plain_config(),
        &dir,
    )
    .unwrap_or_else(|error| panic!("scenario should be written: {error}"));

    let before = dir.join("before");
    let after = dir.join("after");
    assert_eq!(file_names(&before), ["app.log", "app.log.1"]);
    assert_eq!(file_names(&after), ["app.log", "app.log.1", "app.log.2"]);

    // Each file moves up one suffix; the active log is new.
    assert_eq!(
        read(&before.join("app.log.1")),
        read(&after.join("app.log.2"))
    );
    assert_eq!(
        read(&before.join("app.log")),
        read(&after.join("app.log.1"))
    );

    // One contiguous timeline from oldest to newest file.
    let oldest = read(&after.join("app.log.2"));
    let middle = read(&after.join("app.log.1"));
    let newest = read(&after.join("app.log"));
    assert!(last_timestamp(&oldest) < first_timestamp(&middle));
    assert!(last_timestamp(&middle) < first_timestamp(&newest));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn truncation_leaves_a_shorter_file_with_later_events() {
    let dir = fresh_dir("truncation");
    write_scenario(ScenarioKind::Truncation, &plain_config(), &dir)
        .unwrap_or_else(|error| panic!("scenario should be written: {error}"));

    let before = read(&dir.join("before").join("app.log"));
    let after = read(&dir.join("after").join("app.log"));
    assert!(after.len() < before.len());
    assert!(first_timestamp(&after) > last_timestamp(&before));
    assert_eq!(file_names(&dir.join("after")), ["app.log"]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn replacement_leaves_different_content_at_the_same_path() {
    let dir = fresh_dir("replacement");
    write_scenario(ScenarioKind::Replacement, &plain_config(), &dir)
        .unwrap_or_else(|error| panic!("scenario should be written: {error}"));

    let before = read(&dir.join("before").join("app.log"));
    let after = read(&dir.join("after").join("app.log"));
    assert_ne!(before, after);
    assert!(after.len() as u64 >= plain_config().target_bytes);
    assert!(first_timestamp(&after) > last_timestamp(&before));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn scenario_refuses_to_overwrite_existing_output() {
    let dir = fresh_dir("existing");
    fs::create_dir_all(dir.join("before"))
        .unwrap_or_else(|error| panic!("cannot create fixture dir: {error}"));

    let result = write_scenario(ScenarioKind::Truncation, &plain_config(), &dir);
    assert!(result.is_err(), "existing output must not be overwritten");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn scenarios_are_deterministic() {
    let first = fresh_dir("deterministic-a");
    let second = fresh_dir("deterministic-b");
    let config = GeneratorConfig {
        seed: 9,
        ..plain_config()
    };
    for dir in [&first, &second] {
        write_scenario(ScenarioKind::Rotation { rotated_files: 1 }, &config, dir)
            .unwrap_or_else(|error| panic!("scenario should be written: {error}"));
    }
    for name in ["app.log", "app.log.1"] {
        assert_eq!(
            read(&first.join("after").join(name)),
            read(&second.join("after").join(name))
        );
    }

    let _ = fs::remove_dir_all(&first);
    let _ = fs::remove_dir_all(&second);
}
