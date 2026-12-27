//! Reads the four strings the OpenGL driver describes itself with:
//! the only `unsafe` code of this crate.
//!
//! glow offers them only through `HasContext::get_parameter_string`, an
//! `unsafe fn`, because it calls `glGetString` on whatever context is
//! current. The strings go to diagnostics and to the check of the version;
//! nothing else reads them.
#![allow(unsafe_code)]

use eframe::glow::{self, HasContext as _};

use crate::RendererInfo;

/// The strings of `gl`'s driver. Call it in eframe's creation callback,
/// on the thread that runs the window.
///
/// glow's wrapper panics if the driver answers a null pointer or text that
/// is not UTF-8. It does not happen here: egui_glow's painter, which eframe
/// creates before this callback, has already read the same four strings of
/// the same context through the same wrapper.
pub(super) fn read_renderer_info(gl: &glow::Context) -> RendererInfo {
    let read = |name| {
        // SAFETY: `glGetString` needs a context current on this thread and an
        // accepted name. eframe makes the window's context current before it
        // creates the painter and calls the creation callback, on this same
        // thread, and the context lives as long as `gl`. VERSION, VENDOR and
        // RENDERER are accepted since OpenGL 1.0; SHADING_LANGUAGE_VERSION is
        // asked for below only from version 2.0, where OpenGL and OpenGL ES
        // define it.
        unsafe { gl.get_parameter_string(name) }
    };
    let has_shading_language = gl.version().major >= 2;
    RendererInfo {
        version: read(glow::VERSION),
        vendor: read(glow::VENDOR),
        renderer: read(glow::RENDERER),
        shading_language: if has_shading_language {
            read(glow::SHADING_LANGUAGE_VERSION)
        } else {
            String::new()
        },
    }
}
