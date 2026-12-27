use std::error::Error;
use std::fmt;
use std::path::PathBuf;

/// No font to draw log text with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontError {
    /// The environment does not say where Windows is.
    NoWindowsFolder,
    /// None of the monospaced fonts can be used. A proportional one is no
    /// replacement: columns would be in the wrong place.
    NoLogFont {
        /// The font folder that was searched.
        folder: PathBuf,
        /// Each font that was tried, with the reason it cannot be used.
        tried: Vec<(&'static str, String)>,
    },
}

impl fmt::Display for FontError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoWindowsFolder => formatter.write_str(
                "cannot find the Windows font folder: neither WINDIR nor SystemRoot holds a full \
                 path",
            ),
            Self::NoLogFont { folder, tried } => {
                write!(
                    formatter,
                    "no font for log text in {}. Restore one of these fonts in the Windows font \
                     settings:",
                    folder.display()
                )?;
                for (name, reason) in tried {
                    write!(formatter, "\n  {name}: {reason}")?;
                }
                Ok(())
            }
        }
    }
}

impl Error for FontError {}
