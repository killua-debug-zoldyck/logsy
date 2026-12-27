use std::error::Error;
use std::fmt;
use std::io::{self, Write};
use std::path::PathBuf;

use crate::config::{ConfigError, GeneratorConfig};
use crate::encoder::Encoder;
use crate::record::write_record;
use crate::rng::Rng;

/// Ground-truth counts for one generated file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenerationSummary {
    /// Bytes written, including any byte order mark.
    pub bytes: u64,
    /// Logical events written.
    pub records: u64,
    /// Physical lines written, including a final partial line.
    pub physical_lines: u64,
    /// Records that are malformed.
    pub malformed_records: u64,
    /// Records whose timestamp was moved backwards.
    pub out_of_order_records: u64,
    /// The in-order clock value of the last record, before any out-of-order
    /// shift. The next file of a timeline starts one interval later.
    pub last_timestamp_unix_ms: u64,
}

/// Writes a synthetic log for `config` to `out`.
///
/// Memory use is bounded by the largest single record. `out` is written
/// record by record, so wrap files in a buffered writer.
///
/// # Errors
///
/// Returns [`GenerateError::Config`] before writing anything if the
/// configuration is invalid, [`GenerateError::Io`] if writing fails, and
/// [`GenerateError::TimestampOverflow`] if timestamps exceed `u64`.
pub fn generate(
    config: &GeneratorConfig,
    out: &mut impl Write,
) -> Result<GenerationSummary, GenerateError> {
    config.validate()?;

    let mut rng = Rng::new(config.seed);
    let mut encoder = Encoder::new(config.encoding);
    let mut line = String::new();

    let byte_order_mark = encoder.byte_order_mark();
    out.write_all(byte_order_mark)?;
    let mut summary = GenerationSummary {
        bytes: byte_order_mark.len() as u64,
        records: 0,
        physical_lines: 0,
        malformed_records: 0,
        out_of_order_records: 0,
        last_timestamp_unix_ms: config.start_unix_ms,
    };

    loop {
        let in_order_ms = summary
            .records
            .checked_mul(u64::from(config.interval_ms))
            .and_then(|elapsed| config.start_unix_ms.checked_add(elapsed))
            .ok_or(GenerateError::TimestampOverflow)?;

        encoder.clear();
        let outcome = write_record(&mut rng, config, in_order_ms, &mut encoder, &mut line);
        let is_last = summary.bytes + encoder.bytes().len() as u64 >= config.target_bytes;
        if is_last && config.partial_final_record {
            encoder.drop_last_terminator();
        }
        out.write_all(encoder.bytes())?;

        summary.bytes += encoder.bytes().len() as u64;
        summary.records += 1;
        summary.physical_lines += outcome.physical_lines;
        summary.malformed_records += u64::from(outcome.malformed);
        summary.out_of_order_records += u64::from(outcome.out_of_order);
        summary.last_timestamp_unix_ms = in_order_ms;
        if is_last {
            return Ok(summary);
        }
    }
}

/// Generation failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum GenerateError {
    /// The configuration is invalid.
    Config(ConfigError),
    /// Writing the output failed.
    Io(io::Error),
    /// A timestamp would exceed the range of `u64` milliseconds.
    TimestampOverflow,
    /// An output path already exists; generated files never overwrite.
    OutputExists(PathBuf),
    /// A rotation scenario was requested with no rotated files.
    ZeroRotatedFiles,
}

impl fmt::Display for GenerateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(error) => write!(formatter, "invalid configuration: {error}"),
            Self::Io(error) => write!(formatter, "cannot write output: {error}"),
            Self::TimestampOverflow => formatter.write_str(
                "timestamps overflow; use an earlier start, a shorter interval or a smaller size",
            ),
            Self::OutputExists(path) => write!(
                formatter,
                "{} already exists; choose a new output path",
                path.display()
            ),
            Self::ZeroRotatedFiles => {
                formatter.write_str("a rotation scenario needs at least 1 rotated file")
            }
        }
    }
}

impl Error for GenerateError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Config(error) => Some(error),
            Self::Io(error) => Some(error),
            Self::TimestampOverflow | Self::OutputExists(_) | Self::ZeroRotatedFiles => None,
        }
    }
}

impl From<ConfigError> for GenerateError {
    fn from(error: ConfigError) -> Self {
        Self::Config(error)
    }
}

impl From<io::Error> for GenerateError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
