use std::error::Error;
use std::fmt;

/// Text encoding of the generated file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    /// UTF-8 without a byte order mark.
    Utf8,
    /// UTF-8 with a byte order mark.
    Utf8Bom,
    /// UTF-16 little-endian with a byte order mark.
    Utf16Le,
    /// UTF-16 big-endian with a byte order mark.
    Utf16Be,
}

/// Line terminator of the generated file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnding {
    /// `\n` on every line.
    Lf,
    /// `\r\n` on every line.
    CrLf,
    /// `\n` or `\r\n`, chosen per line.
    Mixed,
}

/// Parameters of one generated file. Equal configurations produce identical
/// bytes.
///
/// Rates are per mille (0 to 1000) rather than floating point, so that a
/// configuration is exact and the same on every machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorConfig {
    /// Seed of the pseudo-random generator.
    pub seed: u64,
    /// Generation stops at the first record boundary at or after this many
    /// bytes, including any byte order mark.
    pub target_bytes: u64,
    /// Output encoding.
    pub encoding: Encoding,
    /// Line terminator.
    pub line_ending: LineEnding,
    /// Timestamp of the first record, as UTC Unix milliseconds.
    pub start_unix_ms: u64,
    /// Time between consecutive records.
    pub interval_ms: u32,
    /// Share of records that are an `ERROR` line followed by a stack trace.
    pub multiline_per_mille: u16,
    /// Share of records padded to at least [`long_line_bytes`](Self::long_line_bytes).
    pub long_line_per_mille: u16,
    /// Minimum length in UTF-8 bytes of a long line.
    pub long_line_bytes: u32,
    /// Share of records that are malformed: no timestamp, an impossible
    /// timestamp, invalid encoding or an embedded NUL.
    pub malformed_per_mille: u16,
    /// Share of records whose timestamp is moved back by up to
    /// [`out_of_order_max_ms`](Self::out_of_order_max_ms).
    pub out_of_order_per_mille: u16,
    /// Largest backward shift of an out-of-order record.
    pub out_of_order_max_ms: u32,
    /// Omit the terminator of the last line, leaving a partial record.
    pub partial_final_record: bool,
}

impl Default for GeneratorConfig {
    fn default() -> Self {
        Self {
            seed: 0,
            target_bytes: 1024 * 1024,
            encoding: Encoding::Utf8,
            line_ending: LineEnding::Lf,
            start_unix_ms: 1_767_225_600_000, // 2026-01-01 00:00:00 UTC
            interval_ms: 100,
            multiline_per_mille: 20,
            long_line_per_mille: 1,
            long_line_bytes: 64 * 1024,
            malformed_per_mille: 5,
            out_of_order_per_mille: 0,
            out_of_order_max_ms: 5_000,
            partial_final_record: false,
        }
    }
}

impl GeneratorConfig {
    /// Checks that the configuration can be generated.
    ///
    /// # Errors
    ///
    /// Returns the first [`ConfigError`] found.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.target_bytes == 0 {
            return Err(ConfigError::ZeroTargetSize);
        }
        if self.interval_ms == 0 {
            return Err(ConfigError::ZeroInterval);
        }
        let mix = u32::from(self.multiline_per_mille)
            + u32::from(self.long_line_per_mille)
            + u32::from(self.malformed_per_mille);
        if mix > 1000 {
            return Err(ConfigError::RecordMixAboveOneThousand { total: mix });
        }
        if self.out_of_order_per_mille > 1000 {
            return Err(ConfigError::RateAboveOneThousand {
                name: "out-of-order",
                value: self.out_of_order_per_mille,
            });
        }
        if self.long_line_per_mille > 0 && self.long_line_bytes == 0 {
            return Err(ConfigError::ZeroLongLineLength);
        }
        if self.out_of_order_per_mille > 0 && self.out_of_order_max_ms == 0 {
            return Err(ConfigError::ZeroOutOfOrderShift);
        }
        Ok(())
    }
}

/// A [`GeneratorConfig`] that cannot be generated.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConfigError {
    /// The target size is zero.
    ZeroTargetSize,
    /// The interval between records is zero.
    ZeroInterval,
    /// Multiline, long-line and malformed rates add up to more than 1000.
    RecordMixAboveOneThousand {
        /// The sum of the three rates.
        total: u32,
    },
    /// A per-mille rate is above 1000.
    RateAboveOneThousand {
        /// Which rate.
        name: &'static str,
        /// Its value.
        value: u16,
    },
    /// Long lines are requested with a length of zero.
    ZeroLongLineLength,
    /// Out-of-order records are requested with a maximum shift of zero.
    ZeroOutOfOrderShift,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroTargetSize => formatter.write_str("target size must be at least 1 byte"),
            Self::ZeroInterval => formatter.write_str("interval must be at least 1 ms"),
            Self::RecordMixAboveOneThousand { total } => write!(
                formatter,
                "multiline, long-line and malformed rates add up to {total} per mille; \
                 they must not exceed 1000"
            ),
            Self::RateAboveOneThousand { name, value } => write!(
                formatter,
                "{name} rate is {value} per mille; it must not exceed 1000"
            ),
            Self::ZeroLongLineLength => {
                formatter.write_str("long-line length must be at least 1 byte")
            }
            Self::ZeroOutOfOrderShift => {
                formatter.write_str("out-of-order maximum shift must be at least 1 ms")
            }
        }
    }
}

impl Error for ConfigError {}
