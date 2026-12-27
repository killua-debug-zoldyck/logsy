use rusqlite::{OptionalExtension, params};

use crate::document_name::name_problem;
use crate::{DocumentKind, Workspace, WorkspaceError};

/// Largest document a workspace stores, in bytes: the largest configurable
/// parser profile, the largest of the documents Logsy defines.
pub const MAX_DOCUMENT_LEN: usize = 1024 * 1024;

/// What to do when a document of the same kind and name exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IfPresent {
    /// Keep it and report [`WorkspaceError::NameTaken`].
    Refuse,
    /// Replace it.
    Replace,
}

/// Saved documents: named texts in Logsy's own versioned formats. The
/// workspace stores the text as it is; the format's reader validates it.
impl Workspace {
    /// Saves `text` as the document `name` of `kind`, in one transaction.
    ///
    /// # Errors
    ///
    /// Returns [`WorkspaceError::InvalidName`] for an empty or too long
    /// name, or one with control characters or surrounding spaces,
    /// [`WorkspaceError::DocumentTooLarge`] above [`MAX_DOCUMENT_LEN`],
    /// [`WorkspaceError::NameTaken`] as `if_present` says, and the errors of
    /// writing the workspace.
    pub fn save_document(
        &mut self,
        kind: DocumentKind,
        name: &str,
        text: &str,
        if_present: IfPresent,
    ) -> Result<(), WorkspaceError> {
        if let Some(reason) = name_problem(name) {
            return Err(WorkspaceError::InvalidName { reason });
        }
        check_len(text.len() as u64)?;
        let insert = match if_present {
            IfPresent::Refuse => {
                "INSERT INTO saved_documents (kind, name, text) VALUES (?1, ?2, ?3)
                 ON CONFLICT (kind, name) DO NOTHING"
            }
            IfPresent::Replace => {
                "INSERT INTO saved_documents (kind, name, text) VALUES (?1, ?2, ?3)
                 ON CONFLICT (kind, name) DO UPDATE SET text = excluded.text"
            }
        };
        // One statement is one transaction.
        let saved = self
            .connection
            .execute(insert, params![kind.key(), name, text])
            .map_err(|error| self.database_error(error))?;
        if saved == 0 {
            return Err(WorkspaceError::NameTaken {
                name: name.to_owned(),
            });
        }
        Ok(())
    }

    /// The text of the document `name` of `kind`, or `None` if there is
    /// none.
    ///
    /// # Errors
    ///
    /// Returns [`WorkspaceError::DocumentTooLarge`], without reading it, for
    /// a stored text above [`MAX_DOCUMENT_LEN`], [`WorkspaceError::Damaged`]
    /// for one that is not valid text, and the errors of reading the
    /// workspace.
    pub fn document(
        &self,
        kind: DocumentKind,
        name: &str,
    ) -> Result<Option<String>, WorkspaceError> {
        let failed = |error| self.database_error(error);
        let key = params![kind.key(), name];
        let len: Option<i64> = self
            .connection
            .query_row(
                "SELECT octet_length(text) FROM saved_documents WHERE kind = ?1 AND name = ?2",
                key,
                |row| row.get(0),
            )
            .optional()
            .map_err(failed)?;
        let Some(len) = len else {
            return Ok(None);
        };
        check_len(len.unsigned_abs())?;
        self.connection
            .query_row(
                "SELECT text FROM saved_documents WHERE kind = ?1 AND name = ?2",
                key,
                |row| row.get(0),
            )
            .optional()
            .map_err(failed)
    }

    /// The names of the documents of `kind`, in code point order.
    ///
    /// # Errors
    ///
    /// Returns the errors of reading the workspace.
    pub fn document_names(&self, kind: DocumentKind) -> Result<Vec<String>, WorkspaceError> {
        let names = || -> rusqlite::Result<Vec<String>> {
            self.connection
                .prepare("SELECT name FROM saved_documents WHERE kind = ?1 ORDER BY name")?
                .query_map([kind.key()], |row| row.get(0))?
                .collect()
        };
        names().map_err(|error| self.database_error(error))
    }

    /// Deletes the document `name` of `kind`; `false` if there is none.
    ///
    /// # Errors
    ///
    /// Returns the errors of writing the workspace.
    pub fn delete_document(
        &mut self,
        kind: DocumentKind,
        name: &str,
    ) -> Result<bool, WorkspaceError> {
        self.connection
            .execute(
                "DELETE FROM saved_documents WHERE kind = ?1 AND name = ?2",
                params![kind.key(), name],
            )
            .map(|deleted| deleted > 0)
            .map_err(|error| self.database_error(error))
    }
}

fn check_len(len: u64) -> Result<(), WorkspaceError> {
    if len > MAX_DOCUMENT_LEN as u64 {
        return Err(WorkspaceError::DocumentTooLarge {
            len,
            max: MAX_DOCUMENT_LEN,
        });
    }
    Ok(())
}
