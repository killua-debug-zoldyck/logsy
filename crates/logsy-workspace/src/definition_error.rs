use std::error::Error;
use std::fmt;

use logsy_document::{DocumentError, DocumentErrorKind, KeyLocation};

use crate::{DocumentFileError, WorkspaceError};

/// Why a saved definition, such as a search profile, could not be used or
/// saved. `P` is what can be wrong with that kind of definition.
#[derive(Debug)]
pub enum DefinitionError<P> {
    /// The definition is not valid.
    Invalid {
        /// The key and, for a text, the line and column.
        location: KeyLocation,
        /// What is wrong.
        problem: P,
    },
    /// Its file could not be read or written.
    File(DocumentFileError),
    /// The workspace could not be read or written.
    Workspace(WorkspaceError),
}

impl<P> DefinitionError<P> {
    /// Where an invalid definition's problem is.
    pub fn location(&self) -> Option<&KeyLocation> {
        match self {
            Self::Invalid { location, .. } => Some(location),
            Self::File(_) | Self::Workspace(_) => None,
        }
    }

    /// What is wrong with an invalid definition.
    pub fn problem(&self) -> Option<&P> {
        match self {
            Self::Invalid { problem, .. } => Some(problem),
            Self::File(_) | Self::Workspace(_) => None,
        }
    }
}

impl<P: fmt::Display> fmt::Display for DefinitionError<P> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid { location, problem } => write!(formatter, "{location}{problem}"),
            Self::File(error) => error.fmt(formatter),
            Self::Workspace(error) => error.fmt(formatter),
        }
    }
}

impl<P: Error + 'static> Error for DefinitionError<P> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Invalid { problem, .. } => Some(problem),
            Self::File(error) => Some(error),
            Self::Workspace(error) => Some(error),
        }
    }
}

impl<P: From<DocumentErrorKind>> From<DocumentError> for DefinitionError<P> {
    fn from(error: DocumentError) -> Self {
        Self::Invalid {
            location: error.location,
            problem: error.kind.into(),
        }
    }
}

impl<P> From<DocumentFileError> for DefinitionError<P> {
    fn from(error: DocumentFileError) -> Self {
        Self::File(error)
    }
}

impl<P> From<WorkspaceError> for DefinitionError<P> {
    fn from(error: WorkspaceError) -> Self {
        Self::Workspace(error)
    }
}
