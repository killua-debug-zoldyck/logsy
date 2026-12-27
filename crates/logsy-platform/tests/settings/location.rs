use std::path::PathBuf;

use logsy_platform::default_settings_path;

#[test]
fn the_default_file_is_in_the_users_application_data_folder() {
    // Windows sets APPDATA for every user session, CI included.
    let expected = std::env::var_os("APPDATA")
        .map(|folder| PathBuf::from(folder).join("Logsy").join("settings.toml"));
    assert!(expected.is_some());
    assert_eq!(default_settings_path(), expected);
}
