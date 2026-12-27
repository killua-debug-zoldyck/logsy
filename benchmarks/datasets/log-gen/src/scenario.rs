use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use crate::config::GeneratorConfig;
use crate::generator::{GenerateError, GenerationSummary};
use crate::output_file::{create_new_file, exists_or_io, write_file};

const ACTIVE_LOG: &str = "app.log";

/// A change to a log file, written as `before/` and `after/` snapshots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScenarioKind {
    /// `app.log` is renamed to `app.log.1` (older files shift up by one) and a
    /// new `app.log` starts. `after/` holds `rotated_files` rotated files.
    Rotation {
        /// Number of rotated files after the rotation; at least 1.
        rotated_files: u32,
    },
    /// `app.log` is emptied in place and regrows with later events to about
    /// half its former size (copy-truncate rotation).
    Truncation,
    /// `app.log` is replaced by a new file of the same size with later
    /// events.
    Replacement,
}

/// Writes `dir/before/` and `dir/after/` for `kind`.
///
/// Every file is generated from `config` as one continuous timeline: each
/// file starts one interval after the previous one ends. File `i` of the
/// timeline (oldest first) uses seed `config.seed + i`. Only the newest file
/// honours [`GeneratorConfig::partial_final_record`].
///
/// # Errors
///
/// Returns [`GenerateError::OutputExists`] if `before/` or `after/` already
/// exist (nothing is overwritten), and any error from
/// [`generate`](crate::generate).
pub fn write_scenario(
    kind: ScenarioKind,
    config: &GeneratorConfig,
    dir: &Path,
) -> Result<(), GenerateError> {
    config.validate()?;
    if kind == (ScenarioKind::Rotation { rotated_files: 0 }) {
        return Err(GenerateError::ZeroRotatedFiles);
    }
    let before = create_new_dir(&dir.join("before"))?;
    let after = create_new_dir(&dir.join("after"))?;
    let mut timeline = Timeline::new(config);

    match kind {
        ScenarioKind::Rotation { rotated_files } => {
            for suffix in (1..=rotated_files).rev() {
                timeline.write(&after.join(format!("{ACTIVE_LOG}.{suffix}")), false, 1)?;
            }
            timeline.write(&after.join(ACTIVE_LOG), true, 1)?;
            copy_new(
                &after.join(format!("{ACTIVE_LOG}.1")),
                &before.join(ACTIVE_LOG),
            )?;
            for suffix in 1..rotated_files {
                copy_new(
                    &after.join(format!("{ACTIVE_LOG}.{}", suffix + 1)),
                    &before.join(format!("{ACTIVE_LOG}.{suffix}")),
                )?;
            }
        }
        ScenarioKind::Truncation => {
            timeline.write(&before.join(ACTIVE_LOG), false, 1)?;
            timeline.write(&after.join(ACTIVE_LOG), true, 2)?;
        }
        ScenarioKind::Replacement => {
            timeline.write(&before.join(ACTIVE_LOG), false, 1)?;
            timeline.write(&after.join(ACTIVE_LOG), true, 1)?;
        }
    }
    Ok(())
}

/// Consecutive files of one timeline.
struct Timeline<'a> {
    config: &'a GeneratorConfig,
    next_index: u64,
    next_start_ms: u64,
}

impl<'a> Timeline<'a> {
    fn new(config: &'a GeneratorConfig) -> Self {
        Self {
            config,
            next_index: 0,
            next_start_ms: config.start_unix_ms,
        }
    }

    /// Writes the next file, of `target_bytes / size_divisor` bytes.
    fn write(
        &mut self,
        path: &Path,
        is_newest: bool,
        size_divisor: u64,
    ) -> Result<GenerationSummary, GenerateError> {
        let config = GeneratorConfig {
            seed: self.config.seed.wrapping_add(self.next_index),
            target_bytes: (self.config.target_bytes / size_divisor).max(1),
            start_unix_ms: self.next_start_ms,
            partial_final_record: is_newest && self.config.partial_final_record,
            ..self.config.clone()
        };
        let summary = write_file(&config, path)?;

        self.next_index += 1;
        self.next_start_ms = summary
            .last_timestamp_unix_ms
            .checked_add(u64::from(self.config.interval_ms))
            .ok_or(GenerateError::TimestampOverflow)?;
        Ok(summary)
    }
}

fn create_new_dir(path: &Path) -> Result<PathBuf, GenerateError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(path).map_err(|error| exists_or_io(error, path))?;
    Ok(path.to_owned())
}

fn copy_new(from: &Path, to: &Path) -> Result<(), GenerateError> {
    let mut source = File::open(from)?;
    let mut target = create_new_file(to)?;
    io::copy(&mut source, &mut target)?;
    Ok(())
}
