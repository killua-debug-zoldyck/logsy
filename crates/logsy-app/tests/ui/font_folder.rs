//! Fonts come from the Windows font folder, in a fixed order.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use eframe::egui::FontFamily;
use logsy_app::ui::{
    FontError, bold_log_family, installed_log_fonts, load_fonts, windows_font_folder,
};

use crate::support::{Folder, must};

#[test]
fn consolas_is_the_log_font_and_segoe_ui_the_interface_font() {
    let folder = Folder::new();
    for name in [
        "consola.ttf",
        "CascadiaMono.ttf",
        "lucon.ttf",
        "cour.ttf",
        "segoeui.ttf",
    ] {
        folder.font(name);
    }
    let fonts = must(load_fonts(&folder.0, None));
    assert_eq!(fonts.log_font(), "Consolas");
    assert_eq!(fonts.interface_font(), "Segoe UI");
    let families = &fonts.definitions().families;
    assert_eq!(families[&FontFamily::Monospace], ["Consolas", "Segoe UI"]);
    assert_eq!(
        families[&FontFamily::Proportional],
        ["Segoe UI", "Consolas"]
    );
}

#[test]
fn the_next_font_is_used_when_one_is_missing() {
    let folder = Folder::new();
    folder.font("segoeui.ttf");
    for (file, expected) in [
        ("cour.ttf", "Courier New"),
        ("lucon.ttf", "Lucida Console"),
        ("CascadiaMono.ttf", "Cascadia Mono"),
        ("consola.ttf", "Consolas"),
    ] {
        folder.font(file);
        assert_eq!(must(load_fonts(&folder.0, None)).log_font(), expected);
    }
}

#[test]
fn a_file_that_is_no_font_counts_as_missing() {
    let folder = Folder::new();
    folder.font("segoeui.ttf");
    folder.font("cour.ttf");
    for (name, content) in [
        ("consola.ttf", &b"<html>"[..]),
        ("CascadiaMono.ttf", &b""[..]),
        ("lucon.ttf", &b"\0\x01"[..]),
    ] {
        must(std::fs::write(folder.0.join(name), content));
    }
    assert_eq!(must(load_fonts(&folder.0, None)).log_font(), "Courier New");
}

#[test]
fn without_a_log_font_the_error_names_the_folder_and_every_font_tried() {
    let folder = Folder::new();
    // A proportional font must never stand in for a log font.
    folder.font("segoeui.ttf");
    folder.font("arial.ttf");
    let error = match load_fonts(&folder.0, None) {
        Ok(fonts) => panic!("{} was accepted", fonts.log_font()),
        Err(error) => error.to_string(),
    };
    assert!(error.contains(&folder.0.display().to_string()), "{error}");
    for name in ["Consolas", "Cascadia Mono", "Lucida Console", "Courier New"] {
        assert!(error.contains(name), "{error}");
    }
}

#[test]
fn without_segoe_ui_the_interface_uses_the_log_font() {
    let folder = Folder::new();
    folder.font("consola.ttf");
    let fonts = must(load_fonts(&folder.0, None));
    assert_eq!(fonts.interface_font(), "Consolas");
}

#[test]
fn the_folder_comes_from_the_environment() {
    let environment = |wanted: &'static str, value: &'static str| {
        move |name: &str| (name == wanted).then(|| OsString::from(value))
    };
    for name in ["WINDIR", "SystemRoot"] {
        assert_eq!(
            windows_font_folder(environment(name, r"D:\Win")),
            Ok(PathBuf::from(r"D:\Win\Fonts"))
        );
    }
}

#[test]
fn an_environment_without_a_usable_folder_is_an_error() {
    assert_eq!(
        windows_font_folder(|_| None),
        Err(FontError::NoWindowsFolder)
    );
    for value in ["", "relative", r"C:drive-relative"] {
        assert_eq!(
            windows_font_folder(|_| Some(OsString::from(value))),
            Err(FontError::NoWindowsFolder),
            "{value:?}"
        );
    }
}

#[test]
fn a_missing_folder_is_an_error_and_no_panic() {
    assert!(load_fonts(Path::new(r"C:\no\such\folder\logsy"), None).is_err());
}

#[test]
fn bold_log_text_comes_from_the_same_family_of_fonts() {
    for (file, bold_file, names) in [
        (
            "consola.ttf",
            "consolab.ttf",
            ["Consolas Bold", "Consolas", "Segoe UI"],
        ),
        (
            "cour.ttf",
            "courbd.ttf",
            ["Courier New Bold", "Courier New", "Segoe UI"],
        ),
    ] {
        let folder = Folder::new();
        for name in [file, bold_file, "segoeui.ttf"] {
            folder.font(name);
        }
        let fonts = must(load_fonts(&folder.0, None));
        let definitions = fonts.definitions();
        assert_eq!(definitions.families[&bold_log_family()], names);
        for name in names {
            assert!(definitions.font_data.contains_key(name), "{name}");
        }
    }
}

#[test]
fn without_a_bold_font_of_the_same_kind_there_is_none() {
    let folder = Folder::new();
    for name in ["lucon.ttf", "consolab.ttf", "courbd.ttf"] {
        folder.font(name);
    }
    let fonts = must(load_fonts(&folder.0, None));
    assert_eq!(fonts.log_font(), "Lucida Console");
    let families = &fonts.definitions().families;
    assert!(!families.contains_key(&bold_log_family()));

    let folder = Folder::new();
    folder.font("consola.ttf");
    must(std::fs::write(folder.0.join("consolab.ttf"), "no font"));
    let fonts = must(load_fonts(&folder.0, None));
    let families = &fonts.definitions().families;
    assert!(!families.contains_key(&bold_log_family()));
}

#[test]
fn the_chosen_log_font_is_used_when_it_is_installed() {
    let folder = Folder::new();
    for name in ["consola.ttf", "CascadiaMono.ttf", "segoeui.ttf"] {
        folder.font(name);
    }
    let fonts = must(load_fonts(&folder.0, Some("Cascadia Mono")));
    assert_eq!(fonts.log_font(), "Cascadia Mono");
    assert_eq!(fonts.missing_choice(), None);
    let families = &fonts.definitions().families;
    assert_eq!(
        families[&FontFamily::Monospace],
        ["Cascadia Mono", "Segoe UI"]
    );
    // Consolas has a bold face, Cascadia Mono none here.
    assert!(!families.contains_key(&bold_log_family()));
}

#[test]
fn a_chosen_font_that_is_missing_falls_back_to_consolas_and_says_so() {
    let folder = Folder::new();
    for name in ["consola.ttf", "cour.ttf", "arial.ttf"] {
        folder.font(name);
    }
    // Not installed, not monospaced, unknown, and a file that is no font.
    must(std::fs::write(folder.0.join("lucon.ttf"), "no font"));
    for chosen in ["Lucida Console", "Arial", "Wingdings", "Cascadia Mono"] {
        let fonts = must(load_fonts(&folder.0, Some(chosen)));
        assert_eq!(fonts.log_font(), "Consolas", "{chosen}");
        assert_eq!(fonts.missing_choice(), Some(chosen));
    }
    // Without Consolas, the next font in the usual order.
    must(std::fs::remove_file(folder.0.join("consola.ttf")));
    let fonts = must(load_fonts(&folder.0, Some("Lucida Console")));
    assert_eq!(fonts.log_font(), "Courier New");
    assert_eq!(fonts.missing_choice(), Some("Lucida Console"));
}

#[test]
fn only_installed_monospaced_fonts_can_be_chosen() {
    let folder = Folder::new();
    for name in ["cour.ttf", "consola.ttf", "arial.ttf", "segoeui.ttf"] {
        folder.font(name);
    }
    must(std::fs::write(folder.0.join("lucon.ttf"), "no font"));
    assert_eq!(installed_log_fonts(&folder.0), ["Consolas", "Courier New"]);
    assert!(installed_log_fonts(Path::new(r"C:\no\such\folder\logsy")).is_empty());
}
