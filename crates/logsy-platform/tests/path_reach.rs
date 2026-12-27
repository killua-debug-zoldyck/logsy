//! Which paths would make Windows contact another computer.

use std::path::Path;

use logsy_platform::PathReach;

#[test]
fn only_a_drive_letter_is_not_a_network_path() {
    for (path, expected) in [
        (r"C:\logs\app.log", PathReach::Drive),
        ("c:/logs/app.log", PathReach::Drive),
        (r"\\?\C:\logs\app.log", PathReach::Drive),
        (r"\\server\share\app.log", PathReach::Network),
        ("//server/share/app.log", PathReach::Network),
        (r"\\server@SSL\DavWWWRoot\app.log", PathReach::Network),
        (r"\\?\UNC\server\share\app.log", PathReach::Network),
        (r"\\.\UNC\server\share\app.log", PathReach::Network),
        // Devices, and names that can lead anywhere.
        (
            r"\\?\GLOBALROOT\Device\Mup\server\share\a",
            PathReach::Network,
        ),
        (r"\\.\pipe\x", PathReach::Network),
        (r"\\?\Volume{0}\a", PathReach::Network),
        // Not full paths.
        ("app.log", PathReach::Relative),
        (r"C:app.log", PathReach::Relative),
        (r"\logs\app.log", PathReach::Relative),
        ("", PathReach::Relative),
    ] {
        assert_eq!(PathReach::of(Path::new(path)), expected, "{path:?}");
    }
}
