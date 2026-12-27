//! `logsy.exe` carries a version resource that names the product and its
//! version. Explorer shows it under Properties › Details, and a code-signing
//! service checks it before it signs the file (docs/release-process.md).

use std::process::Command;

/// The version resource of the built `logsy.exe`, as Windows reads it.
fn version_info(field: &str) -> String {
    let exe = env!("CARGO_BIN_EXE_logsy");
    let script = format!("(Get-Item -LiteralPath $env:LOGSY_EXE).VersionInfo.{field}");
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .env("LOGSY_EXE", exe)
        .output()
        .unwrap_or_else(|error| panic!("powershell.exe could not run: {error}"));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

#[test]
fn names_the_product() {
    assert_eq!(version_info("ProductName"), "Logsy");
    assert_eq!(version_info("FileDescription"), "Logsy");
    assert_eq!(version_info("OriginalFilename"), "logsy.exe");
}

#[test]
fn carries_the_package_version() {
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(version_info("ProductVersion"), version);
    assert_eq!(version_info("FileVersion"), version);
    let numbers = format!(
        "{}.{}.{}.0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let file_numbers = version_info("FileMajorPart")
        + "."
        + &version_info("FileMinorPart")
        + "."
        + &version_info("FileBuildPart")
        + "."
        + &version_info("FilePrivatePart");
    assert_eq!(file_numbers, numbers);
}
