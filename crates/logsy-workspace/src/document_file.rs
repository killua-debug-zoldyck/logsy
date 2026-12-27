use std::error::Error;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::new_file::{NewFile, NewFileError};

/// Why a document's file could not be read or written. What is wrong with
/// the document itself is reported by its own format.
#[derive(Debug)]
#[non_exhaustive]
pub enum DocumentFileError {
    /// The file could not be read.
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The file is not UTF-8 text.
    NotUtf8 {
        /// The file.
        path: PathBuf,
    },
    /// Something is already at the path to export to.
    AlreadyExists {
        /// The path.
        path: PathBuf,
    },
    /// The file could not be created or written.
    Write {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
}

impl fmt::Display for DocumentFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => {
                write!(formatter, "could not read {}: {source}", path.display())
            }
            Self::NotUtf8 { path } => {
                write!(formatter, "{} is not valid UTF-8 text", path.display())
            }
            Self::AlreadyExists { path } => write!(
                formatter,
                "{} already exists and an export never overwrites anything: choose another name",
                path.display()
            ),
            Self::Write { path, source } => {
                write!(formatter, "could not write {}: {source}", path.display())
            }
        }
    }
}

impl Error for DocumentFileError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. } | Self::Write { source, .. } => Some(source),
            Self::NotUtf8 { .. } | Self::AlreadyExists { .. } => None,
        }
    }
}

impl From<NewFileError> for DocumentFileError {
    fn from(error: NewFileError) -> Self {
        match error {
            NewFileError::AlreadyExists { path } => Self::AlreadyExists { path },
            NewFileError::Create { path, source } | NewFileError::Write { path, source } => {
                Self::Write { path, source }
            }
        }
    }
}

/// The text of the document file at `path`, of which at most `max_len + 1`
/// bytes are read: a text longer than `max_len` is cut there, and whoever
/// parses it refuses it for its length.
pub(crate) fn read_document_file(path: &Path, max_len: usize) -> Result<String, DocumentFileError> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(max_len as u64 + 1).read_to_end(&mut bytes))
        .map_err(|source| DocumentFileError::Read {
            path: path.to_owned(),
            source,
        })?;
    if bytes.len() > max_len {
        // The cut may be inside a character; only the length matters now.
        return Ok(String::from_utf8_lossy(&bytes).into_owned());
    }
    String::from_utf8(bytes).map_err(|_| DocumentFileError::NotUtf8 {
        path: path.to_owned(),
    })
}

/// Writes `text` to a new file at `path`.
///
/// If writing fails, the file is removed again: part of a document can be a
/// valid document that means something else.
pub(crate) fn write_document_file(path: &Path, text: &str) -> Result<(), DocumentFileError> {
    let mut file = NewFile::create(path.to_owned())?;
    let written = file.write(text.as_bytes()).and_then(|()| file.finish());
    if let Err(error) = written {
        let created = file.path().to_owned();
        drop(file);
        // Best effort: the error above is the one to report.
        let _ = fs::remove_file(created);
        return Err(error.into());
    }
    Ok(())
}
