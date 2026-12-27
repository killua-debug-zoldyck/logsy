use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

/// A file this process created, for everything Logsy exports: it is made
/// only if nothing exists at its path, so an export can never overwrite a
/// source or any other file.
pub(crate) struct NewFile {
    path: PathBuf,
    writer: BufWriter<File>,
    len: u64,
}

/// Why a [`NewFile`] could not be created or written.
pub(crate) enum NewFileError {
    AlreadyExists { path: PathBuf },
    Create { path: PathBuf, source: io::Error },
    Write { path: PathBuf, source: io::Error },
}

impl NewFile {
    pub(crate) fn create(path: PathBuf) -> Result<Self, NewFileError> {
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => Ok(Self {
                path,
                writer: BufWriter::new(file),
                len: 0,
            }),
            // Windows may report an existing folder as "access denied".
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists || path.is_dir() => {
                Err(NewFileError::AlreadyExists { path })
            }
            Err(source) => Err(NewFileError::Create { path, source }),
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Bytes written so far.
    pub(crate) fn len(&self) -> u64 {
        self.len
    }

    pub(crate) fn write(&mut self, bytes: &[u8]) -> Result<(), NewFileError> {
        let written = self.writer.write_all(bytes);
        written.map_err(|source| self.write_error(source))?;
        self.len += bytes.len() as u64;
        Ok(())
    }

    /// Flushes and syncs the file to disk.
    pub(crate) fn finish(&mut self) -> Result<(), NewFileError> {
        let synced = self
            .writer
            .flush()
            .and_then(|()| self.writer.get_ref().sync_all());
        synced.map_err(|source| self.write_error(source))
    }

    fn write_error(&self, source: io::Error) -> NewFileError {
        NewFileError::Write {
            path: self.path.clone(),
            source,
        }
    }
}

/// Creates the folder of an export, which must not exist.
pub(crate) fn create_new_folder(path: &Path) -> Result<(), NewFileError> {
    fs::create_dir(path).map_err(|source| {
        let path = path.to_owned();
        if source.kind() == io::ErrorKind::AlreadyExists {
            NewFileError::AlreadyExists { path }
        } else {
            NewFileError::Create { path, source }
        }
    })
}
