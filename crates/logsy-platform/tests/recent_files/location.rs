use std::path::PathBuf;

use logsy_platform::default_recent_files_path;

#[test]
fn the_default_file_is_in_the_users_local_application_data_folder() {
    // Windows sets LOCALAPPDATA for every user session, CI included.
    let expected = std::env::var_os("LOCALAPPDATA")
        .map(|folder| PathBuf::from(folder).join("Logsy").join("recent.toml"));
    assert!(expected.is_some());
    assert_eq!(default_recent_files_path(), expected);
}
