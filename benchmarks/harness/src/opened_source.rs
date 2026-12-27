use std::path::Path;

use logsy_io::{
    DEFAULT_MAX_READ_LEN, EncodingChoice, PositionedReader, ReadLimits, ResolvedEncoding,
    detect_source_encoding,
};

use crate::BenchError;

/// Opens the dataset as the product does: read-only, with its encoding
/// detected, and a read limit large enough for `chunk_len`.
pub(crate) fn open(
    path: &Path,
    chunk_len: usize,
) -> Result<(PositionedReader, ResolvedEncoding), BenchError> {
    let limits = ReadLimits::new(chunk_len.max(DEFAULT_MAX_READ_LEN))?;
    let reader = PositionedReader::open(path, limits)?;
    let encoding = detect_source_encoding(&reader, EncodingChoice::Detect)?;
    Ok((reader, encoding))
}

const BYTES_PER_MIB: f64 = 1024.0 * 1024.0;

/// Throughput in MiB/s of `bytes` in `seconds`.
pub(crate) fn mib_per_second(bytes: u64, seconds: f64) -> f64 {
    bytes as f64 / BYTES_PER_MIB / seconds
}
