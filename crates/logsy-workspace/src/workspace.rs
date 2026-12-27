use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::config::DbConfig;
use rusqlite::{Connection, OpenFlags};

use crate::WorkspaceError;
use crate::workspace_schema::{create_schema, prepare_schema};

/// How long an operation waits for another program that is writing the same
/// workspace before it reports [`WorkspaceError::Busy`].
const BUSY_TIMEOUT: Duration = Duration::from_secs(2);

/// An open workspace file: one SQLite database that holds an investigation's
/// metadata (ADR 0012). It never holds log records.
///
/// Every save is one transaction, so a crash or a power cut leaves either
/// the old content or the new one. Preferences are not here; they live in
/// `settings.toml`, so damage to one never affects the other.
///
/// The methods read and write files and can wait for another program for up
/// to two seconds: call them from a worker thread, never from the UI thread.
#[derive(Debug)]
pub struct Workspace {
    pub(crate) path: PathBuf,
    pub(crate) connection: Connection,
}

impl Workspace {
    /// Creates a new workspace file at `path`, in an existing folder.
    ///
    /// # Errors
    ///
    /// Returns [`WorkspaceError::AlreadyExists`] if anything is at `path`
    /// (nothing is ever replaced), and another [`WorkspaceError`] if the
    /// file cannot be created. A file this call created is then removed.
    pub fn create(path: &Path) -> Result<Self, WorkspaceError> {
        Self::create_initialized(path, |_| Ok(()))
    }

    pub(crate) fn create_initialized(
        path: &Path,
        initialize: impl FnOnce(&mut Self) -> Result<(), WorkspaceError>,
    ) -> Result<Self, WorkspaceError> {
        use std::os::windows::fs::OpenOptionsExt;

        // Share reads and writes with SQLite, but keep the new file from
        // being renamed or replaced during schema creation and the first save.
        const SHARE_READ_WRITE: u32 = 3;
        let created_file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(SHARE_READ_WRITE)
            .open(path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                return Err(WorkspaceError::AlreadyExists {
                    path: path.to_owned(),
                });
            }
            Err(source) => {
                return Err(WorkspaceError::Access {
                    path: path.to_owned(),
                    source,
                });
            }
        };
        let created = connect(path).and_then(|mut connection| {
            create_schema(&mut connection)
                .map_err(|error| WorkspaceError::from_database(path, error))?;
            let mut workspace = Self {
                path: path.to_owned(),
                connection,
            };
            initialize(&mut workspace)?;
            Ok(workspace)
        });
        drop(created_file);
        if created.is_err()
            && let Err(source) = fs::remove_file(path)
            && source.kind() != io::ErrorKind::NotFound
        {
            return Err(WorkspaceError::Access {
                path: path.to_owned(),
                source,
            });
        }
        created
    }

    /// Opens the workspace at `path`, bringing an older schema up to date.
    ///
    /// The file is checked first: that it is a Logsy workspace, that its
    /// schema is not newer than this Logsy knows, and that SQLite finds no
    /// damage. A file that fails a check is left as it is.
    ///
    /// # Errors
    ///
    /// Returns [`WorkspaceError::Missing`], [`WorkspaceError::NotAWorkspace`],
    /// [`WorkspaceError::NewerSchema`], [`WorkspaceError::Damaged`],
    /// [`WorkspaceError::Busy`] or the error of opening the file.
    pub fn open(path: &Path) -> Result<Self, WorkspaceError> {
        let mut connection = connect(path)?;
        prepare_schema(path, &mut connection)?;
        Ok(Self {
            path: path.to_owned(),
            connection,
        })
    }

    /// The workspace file, as it was given.
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn database_error(&self, error: rusqlite::Error) -> WorkspaceError {
        WorkspaceError::from_database(&self.path, error)
    }
}

/// Connects to the existing file at `path`.
fn connect(path: &Path) -> Result<Connection, WorkspaceError> {
    // The canonical path is in extended-length form, which SQLite needs for
    // paths beyond MAX_PATH, and can never look like an SQLite URI.
    let canonical = fs::canonicalize(path).map_err(|source| {
        if source.kind() == io::ErrorKind::NotFound {
            WorkspaceError::Missing {
                path: path.to_owned(),
            }
        } else {
            WorkspaceError::Access {
                path: path.to_owned(),
                source,
            }
        }
    })?;
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    Connection::open_with_flags(canonical, flags)
        .and_then(|connection| {
            connection.busy_timeout(BUSY_TIMEOUT)?;
            // A workspace may come from someone else: its schema must not be
            // able to run anything with side effects, and SQL must not be
            // able to corrupt the file on purpose.
            connection.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
            connection.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
            Ok(connection)
        })
        .map_err(|error| WorkspaceError::from_database(path, error))
}

#[cfg(test)]
mod creation_tests {
    use super::*;

    #[test]
    fn failed_first_write_removes_only_a_new_file() {
        let folder = std::env::temp_dir().join(format!("logsy-first-save-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("case.logsy");
        let fail = |db: &mut Workspace| {
            db.connection.execute_batch("PRAGMA query_only=ON").unwrap();
            db.save_investigation(&crate::SavedInvestigation::default())
        };
        assert!(Workspace::create_initialized(&path, fail).is_err());
        assert!(!path.exists());
        fs::write(&path, b"mine").unwrap();
        assert!(matches!(
            Workspace::create_initialized(&path, fail),
            Err(WorkspaceError::AlreadyExists { .. })
        ));
        assert_eq!(fs::read(&path).unwrap(), b"mine");
        fs::remove_dir_all(folder).unwrap();
    }
}
