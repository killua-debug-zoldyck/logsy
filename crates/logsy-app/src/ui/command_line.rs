use std::error::Error;
use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

/// What `logsy --help` prints.
pub const USAGE: &str = "\
Logsy, a log viewer for Windows.

Usage: logsy [FILE OR FOLDER]...

Each file opens in a tab. Of a folder, its own files open, without subfolders.
Files are only read.

Options:
  -h, --help    Show this help
  --            Everything after this is a path, also if it starts with -
";

/// What the command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandLine {
    /// Open the window with these files and folders.
    OpenWindow {
        /// The paths, as they were given.
        paths: Vec<PathBuf>,
    },
    /// Print [`USAGE`] and end.
    ShowHelp,
}

impl CommandLine {
    /// Reads the arguments after the program's name. A path need not exist:
    /// its tab says what is wrong with it.
    ///
    /// # Errors
    ///
    /// Returns [`UsageError`] for an option that Logsy does not know.
    pub fn parse(arguments: impl Iterator<Item = OsString>) -> Result<Self, UsageError> {
        let mut paths = Vec::new();
        let mut only_paths = false;
        for argument in arguments {
            let is_option = argument.as_encoded_bytes().starts_with(b"-");
            if only_paths || !(is_option || argument == "/?") {
                paths.push(PathBuf::from(argument));
            } else if argument == "--" {
                only_paths = true;
            } else if argument == "-h" || argument == "--help" || argument == "/?" {
                return Ok(Self::ShowHelp);
            } else {
                return Err(UsageError {
                    option: argument.to_string_lossy().into_owned(),
                });
            }
        }
        Ok(Self::OpenWindow { paths })
    }
}

/// An option that Logsy does not know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageError {
    option: String,
}

impl fmt::Display for UsageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "unknown option {:?}. Run `logsy --help`",
            self.option
        )
    }
}

impl Error for UsageError {}
