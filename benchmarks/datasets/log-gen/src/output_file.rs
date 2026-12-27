use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::Path;

use crate::config::GeneratorConfig;
use crate::generator::{GenerateError, GenerationSummary, generate};

/// Generates `config` into a new file at `path`.
///
/// # Errors
///
/// Returns [`GenerateError::OutputExists`] if `path` exists (it is never
/// overwritten), and any error from [`generate`].
pub fn write_file(
    config: &GeneratorConfig,
    path: &Path,
) -> Result<GenerationSummary, GenerateError> {
    config.validate()?;
    let mut out = BufWriter::new(create_new_file(path)?);
    let summary = generate(config, &mut out)?;
    out.flush()?;
    Ok(summary)
}

/// Opens `path` for writing, failing if it already exists.
pub(crate) fn create_new_file(path: &Path) -> Result<File, GenerateError> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| exists_or_io(error, path))
}

pub(crate) fn exists_or_io(error: io::Error, path: &Path) -> GenerateError {
    if error.kind() == io::ErrorKind::AlreadyExists {
        GenerateError::OutputExists(path.to_owned())
    } else {
        GenerateError::Io(error)
    }
}
