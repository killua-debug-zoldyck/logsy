//! A window that cannot open says why, and what to do.

use eframe::egui_glow::PainterError;
use logsy_app::ui::StartError;
use logsy_app::{OpenGlVersion, RendererInfo, RendererProblem};

/// What Windows' own renderer reports, as in a Remote Desktop session
/// without a graphics card.
fn gdi_generic() -> StartError {
    let driver = RendererInfo {
        version: "1.1.0".to_owned(),
        vendor: "Microsoft Corporation".to_owned(),
        renderer: "GDI Generic".to_owned(),
        shading_language: String::new(),
    };
    StartError::UnusableOpenGl {
        problem: RendererProblem::TooOld(OpenGlVersion { major: 1, minor: 1 }),
        driver,
    }
}

#[test]
fn a_failure_of_the_renderer_names_opengl_and_a_remedy() {
    let error = eframe::Error::OpenGL(PainterError::from("no such function".to_owned()));
    let message = StartError::from(error).to_string();
    for expected in [
        "OpenGL 3.3",
        "no such function",
        "graphics driver",
        "Remote Desktop",
    ] {
        assert!(message.contains(expected), "{expected} not in {message}");
    }
}

#[test]
fn an_unusable_opengl_says_what_was_found_and_what_to_try() {
    let message = gdi_generic().to_string();
    for expected in [
        "needs OpenGL 3.3",
        "offers OpenGL 1.1",
        r#"renderer "GDI Generic""#,
        r#"vendor "Microsoft Corporation""#,
        "current graphics driver",
        "Remote Desktop session that uses the graphics card",
    ] {
        assert!(message.contains(expected), "{expected} not in {message}");
    }
}

#[test]
fn an_error_of_logsy_itself_passes_through_unchanged() {
    let expected = gdi_generic().to_string();
    let wrapped = eframe::Error::AppCreation(Box::new(gdi_generic()));
    assert_eq!(StartError::from(wrapped).to_string(), expected);
}

#[test]
fn another_failure_keeps_its_cause() {
    let wrapped = eframe::Error::AppCreation("the cause".into());
    let message = StartError::from(wrapped).to_string();
    assert!(message.contains("the cause"), "{message}");
}
