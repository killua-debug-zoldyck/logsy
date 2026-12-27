use std::error::Error;
use std::fmt;

use super::{FontError, UsageError};
use crate::{MIN_OPENGL_VERSION, RendererInfo, RendererProblem, SessionError};

/// What to do when OpenGL is missing or cannot be used.
const OPENGL_REMEDY: &str = "Install the current graphics driver from the maker of the graphics \
     card. In a Remote Desktop session or a virtual machine without a graphics card, Windows \
     offers only OpenGL 1.1: use a Remote Desktop session that uses the graphics card of the \
     remote machine, or start Logsy on a machine with a graphics driver.";

/// Why Logsy could not start.
#[derive(Debug)]
pub enum StartError {
    /// The command line has an argument without a meaning.
    Usage(UsageError),
    /// No font to draw log text with.
    Fonts(FontError),
    /// The worker threads did not start.
    Workers(SessionError),
    /// OpenGL exists, but the renderer cannot draw with it: see
    /// [`check_opengl_version`](crate::check_opengl_version).
    UnusableOpenGl {
        /// What the driver offers instead.
        problem: RendererProblem,
        /// How the driver describes itself.
        driver: RendererInfo,
    },
    /// No OpenGL that can draw a window.
    NoOpenGl {
        /// What the renderer said.
        cause: String,
    },
    /// The window could not be opened or failed while it was open.
    Window {
        /// What the system said.
        cause: String,
    },
}

impl From<eframe::Error> for StartError {
    fn from(error: eframe::Error) -> Self {
        match error {
            eframe::Error::AppCreation(error) => match error.downcast::<Self>() {
                Ok(own) => *own,
                Err(other) => Self::Window {
                    cause: other.to_string(),
                },
            },
            error @ (eframe::Error::Glutin(_)
            | eframe::Error::NoGlutinConfigs(..)
            | eframe::Error::OpenGL(_)) => Self::NoOpenGl {
                cause: error.to_string(),
            },
            error @ (eframe::Error::Winit(_) | eframe::Error::WinitEventLoop(_)) => Self::Window {
                cause: error.to_string(),
            },
        }
    }
}

impl fmt::Display for StartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let needed = MIN_OPENGL_VERSION;
        match self {
            Self::Usage(error) => error.fmt(formatter),
            Self::Fonts(error) => error.fmt(formatter),
            Self::Workers(error) => write!(formatter, "cannot start the worker threads: {error}"),
            Self::UnusableOpenGl { problem, driver } => write!(
                formatter,
                "Logsy needs OpenGL {needed} or newer to draw its window, and this system offers \
                 {problem} ({driver}). {OPENGL_REMEDY}"
            ),
            Self::NoOpenGl { cause } => write!(
                formatter,
                "Logsy needs OpenGL {needed} or newer to draw its window, and none could be \
                 started: {cause}. {OPENGL_REMEDY}"
            ),
            Self::Window { cause } => write!(formatter, "the window failed: {cause}"),
        }
    }
}

impl Error for StartError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Usage(error) => Some(error),
            Self::Fonts(error) => Some(error),
            Self::Workers(error) => Some(error),
            Self::UnusableOpenGl { .. } | Self::NoOpenGl { .. } | Self::Window { .. } => None,
        }
    }
}
