//! Which OpenGL Logsy can draw with, decided from the strings the driver
//! gives: the strings below are as real drivers report them.

use logsy_app::{
    MIN_OPENGL_VERSION, OpenGlVersion, RendererInfo, RendererProblem, check_opengl_version,
};

fn version(major: u32, minor: u32) -> OpenGlVersion {
    OpenGlVersion { major, minor }
}

#[test]
fn the_renderer_needs_desktop_opengl_3_3() {
    assert_eq!(MIN_OPENGL_VERSION, version(3, 3));
}

#[test]
fn current_drivers_are_accepted_with_their_version() {
    for (text, expected) in [
        ("4.6.0 NVIDIA 566.36", version(4, 6)),
        (
            "4.6.0 Compatibility Profile Context 24.10.1.241018",
            version(4, 6),
        ),
        ("4.6.0 - Build 31.0.101.5186", version(4, 6)),
        (
            "4.5 (Core Profile) Mesa 24.2.0 (git-7cdba8ff5f)",
            version(4, 5),
        ),
        ("3.3.0 NVIDIA 617.24", version(3, 3)),
        ("3.3 (Core Profile) Mesa 12.0.0-rc2", version(3, 3)),
        ("3.3", version(3, 3)),
        ("  4.1 Metal - 88  ", version(4, 1)),
        ("4.6.x", version(4, 6)),
    ] {
        assert_eq!(check_opengl_version(text), Ok(expected), "{text:?}");
    }
}

#[test]
fn an_older_opengl_is_refused_with_what_it_is() {
    for (text, found) in [
        ("1.1.0", version(1, 1)),
        ("3.1.0 - Build 9.17.10.4459", version(3, 1)),
        ("3.2.0 NVIDIA 260.99", version(3, 2)),
        ("2.1 Mesa 12.0.0-rc2", version(2, 1)),
        ("3.1 (Core Profile) Mesa 12.0.0-rc2", version(3, 1)),
    ] {
        assert_eq!(
            check_opengl_version(text),
            Err(RendererProblem::TooOld(found)),
            "{text:?}"
        );
    }
}

#[test]
fn opengl_es_is_refused_whatever_its_version() {
    for (text, found) in [
        ("OpenGL ES 3.2 Mesa 24.2.0", version(3, 2)),
        ("OpenGL ES 3.0 Mesa 12.0.0-rc2", version(3, 0)),
        (
            "OpenGL ES 3.0 (ANGLE 2.1.0 git hash: f2f4e0d)",
            version(3, 0),
        ),
        ("OpenGL ES-CM 1.1 Mesa 20.0.8", version(1, 1)),
    ] {
        assert_eq!(
            check_opengl_version(text),
            Err(RendererProblem::Embedded(found)),
            "{text:?}"
        );
    }
}

#[test]
fn a_version_that_cannot_be_read_is_refused() {
    for text in [
        "",
        "   ",
        "GDI Generic",
        "4",
        "4.",
        ".6",
        "4.x",
        "four.six",
        "-4.6",
        "+4.6",
        "4.6garbage",
        "99999999999.0",
        "OpenGL ES",
        "OpenGL ES-CM",
        "\u{0}\u{1b}[2J",
    ] {
        assert_eq!(
            check_opengl_version(text),
            Err(RendererProblem::Unreadable),
            "{text:?}"
        );
    }
}

#[test]
fn a_problem_says_what_was_found() {
    assert_eq!(
        RendererProblem::TooOld(version(1, 1)).to_string(),
        "OpenGL 1.1"
    );
    assert_eq!(
        RendererProblem::Embedded(version(3, 2)).to_string(),
        "OpenGL ES 3.2, which is not desktop OpenGL"
    );
    assert_eq!(
        RendererProblem::Unreadable.to_string(),
        "an OpenGL version that Logsy cannot read"
    );
}

fn gdi_generic() -> RendererInfo {
    RendererInfo {
        version: "1.1.0".to_owned(),
        vendor: "Microsoft Corporation".to_owned(),
        renderer: "GDI Generic".to_owned(),
        shading_language: String::new(),
    }
}

#[test]
fn the_description_names_all_four_strings() {
    assert_eq!(
        gdi_generic().to_string(),
        r#"OpenGL "1.1.0", GLSL "", renderer "GDI Generic", vendor "Microsoft Corporation""#
    );
    let llvmpipe = RendererInfo {
        version: "4.5 (Core Profile) Mesa 24.2.0".to_owned(),
        vendor: "Mesa".to_owned(),
        renderer: "llvmpipe (LLVM 18.1.8, 256 bits)".to_owned(),
        shading_language: "4.50".to_owned(),
    };
    assert_eq!(
        llvmpipe.to_string(),
        r#"OpenGL "4.5 (Core Profile) Mesa 24.2.0", GLSL "4.50", renderer "llvmpipe (LLVM 18.1.8, 256 bits)", vendor "Mesa""#
    );
}

#[test]
fn the_description_escapes_control_characters_and_quotes() {
    let odd = RendererInfo {
        renderer: "a\u{1b}[2J\"b\nc".to_owned(),
        ..gdi_generic()
    };
    let text = odd.to_string();
    assert!(text.contains(r#"renderer "a\u{1b}[2J\"b\nc""#), "{text}");
    assert!(!text.chars().any(char::is_control), "{text:?}");
}

#[test]
fn the_description_bounds_each_string() {
    let limit = RendererInfo::MAX_SHOWN_CHARS;
    let huge = RendererInfo {
        vendor: "é".repeat(limit * 4),
        ..gdi_generic()
    };
    let text = huge.to_string();
    let shown = format!("vendor \"{}…\"", "é".repeat(limit));
    assert!(text.ends_with(&shown), "{text}");
    let exact = RendererInfo {
        vendor: "v".repeat(limit),
        ..gdi_generic()
    };
    assert!(
        exact
            .to_string()
            .ends_with(&format!("vendor \"{}\"", "v".repeat(limit)))
    );
}
