//! Whether the OpenGL that the driver offers can draw Logsy's window (ADR
//! 0001 "Renderer compatibility"), and how the driver is described in
//! diagnostics.
//!
//! The renderer is glow, built for desktop OpenGL 3.3. The decision is made
//! from `GL_VERSION` alone, as the driver wrote it, so that it can be tested
//! with the strings real drivers give. The driver's strings are untrusted
//! text: they are shown bounded, with control characters escaped.

use std::fmt;

/// The oldest OpenGL that the renderer is built for (ADR 0001).
pub const MIN_OPENGL_VERSION: OpenGlVersion = OpenGlVersion { major: 3, minor: 3 };

/// An OpenGL version, as `<major>.<minor>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OpenGlVersion {
    /// The major version.
    pub major: u32,
    /// The minor version.
    pub minor: u32,
}

impl fmt::Display for OpenGlVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.major, self.minor)
    }
}

/// Why the renderer cannot draw with the OpenGL that the driver offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RendererProblem {
    /// Desktop OpenGL older than [`MIN_OPENGL_VERSION`].
    TooOld(OpenGlVersion),
    /// OpenGL ES, of any version: Logsy's renderer was measured on desktop
    /// OpenGL only.
    Embedded(OpenGlVersion),
    /// `GL_VERSION` does not start with `<major>.<minor>`.
    Unreadable,
}

impl fmt::Display for RendererProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooOld(version) => write!(formatter, "OpenGL {version}"),
            Self::Embedded(version) => {
                write!(
                    formatter,
                    "OpenGL ES {version}, which is not desktop OpenGL"
                )
            }
            Self::Unreadable => formatter.write_str("an OpenGL version that Logsy cannot read"),
        }
    }
}

/// Decides from `GL_VERSION` whether the renderer can draw.
///
/// Desktop OpenGL reports `<major>.<minor>[.<release>][ <vendor text>]`;
/// OpenGL ES reports `OpenGL ES[-<profile>] <major>.<minor>[ <vendor text>]`.
///
/// # Errors
///
/// Returns the [`RendererProblem`]: OpenGL ES, a version below
/// [`MIN_OPENGL_VERSION`], or a version that cannot be read.
pub fn check_opengl_version(text: &str) -> Result<OpenGlVersion, RendererProblem> {
    let mut words = text.split_whitespace();
    let first = words.next().ok_or(RendererProblem::Unreadable)?;
    let embedded = first == "OpenGL" && words.next().is_some_and(|word| word.starts_with("ES"));
    let number = if embedded { words.next() } else { Some(first) };
    let version = number
        .and_then(parse_release)
        .ok_or(RendererProblem::Unreadable)?;
    if embedded {
        Err(RendererProblem::Embedded(version))
    } else if version < MIN_OPENGL_VERSION {
        Err(RendererProblem::TooOld(version))
    } else {
        Ok(version)
    }
}

/// `<major>.<minor>`, each decimal digits only. What follows the minor
/// version, such as a release number, does not change the decision.
fn parse_release(word: &str) -> Option<OpenGlVersion> {
    let mut parts = word.split('.');
    let major = parse_digits(parts.next()?)?;
    let minor = parse_digits(parts.next()?)?;
    Some(OpenGlVersion { major, minor })
}

fn parse_digits(part: &str) -> Option<u32> {
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

/// The four strings the OpenGL driver describes itself with, as it wrote
/// them. Its [`Display`](fmt::Display) is the diagnostics line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RendererInfo {
    /// `GL_VERSION`.
    pub version: String,
    /// `GL_VENDOR`.
    pub vendor: String,
    /// `GL_RENDERER`.
    pub renderer: String,
    /// `GL_SHADING_LANGUAGE_VERSION`; empty where OpenGL has none (1.x).
    pub shading_language: String,
}

impl RendererInfo {
    /// The most characters shown of each string. Real drivers use well under
    /// 100; the bound keeps a faulty one from filling the console.
    pub const MAX_SHOWN_CHARS: usize = 200;
}

impl fmt::Display for RendererInfo {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "OpenGL {}, GLSL {}, renderer {}, vendor {}",
            Shown(&self.version),
            Shown(&self.shading_language),
            Shown(&self.renderer),
            Shown(&self.vendor)
        )
    }
}

/// A driver string in quotes: at most [`RendererInfo::MAX_SHOWN_CHARS`]
/// characters, then `…`, with quotes and control characters escaped.
struct Shown<'text>(&'text str);

impl fmt::Display for Shown<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let limit = RendererInfo::MAX_SHOWN_CHARS;
        let (kept, cut) = match self.0.char_indices().nth(limit) {
            Some((end, _)) => (&self.0[..end], true),
            None => (self.0, false),
        };
        write!(formatter, "\"{}", kept.escape_debug())?;
        if cut {
            formatter.write_str("…")?;
        }
        formatter.write_str("\"")
    }
}
