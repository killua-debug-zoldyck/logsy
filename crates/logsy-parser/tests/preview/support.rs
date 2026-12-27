//! Shared helpers: a log on disk and previews of it.

use std::fmt::Display;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_io::{
    EncodingChoice, PositionedReader, ReadLimits, ResolvedEncoding, decode, detect_source_encoding,
};
use logsy_model::{ByteSpan, CancellationToken, FileGeneration, SourceId};
use logsy_parser::{
    PreviewError, PreviewInput, PreviewLimit, PreviewOutcome, PreviewRange, ProfileLimits,
    ProfilePreview, SearchConfig, preview_profile,
};

pub const GENERATION: FileGeneration = FileGeneration::from_raw(2);

/// Seconds since 1970, a level, and two fields; lines without a time belong
/// to the record before them.
pub const PROFILE: &str = r#"schema_version = 1
name = "preview"
[timestamp]
pattern = '^(?<timestamp>\S*\d) '
format = "%s"
[severity]
pattern = '^\S+ (?<severity>[A-Z]+)'
[[fields]]
name = "took"
pattern = 'took=(?<took>\S+)'
type = "integer"
unit = "ms"
[[fields]]
name = "user"
pattern = 'user=(?<user>\S+)'
[multiline]
strategy = "timestamp_boundary"
"#;

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// One log file, removed when dropped.
pub struct Log {
    pub path: PathBuf,
    pub bytes: Vec<u8>,
    pub reader: PositionedReader,
    pub encoding: ResolvedEncoding,
}

impl Drop for Log {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

impl Log {
    pub fn new(bytes: &[u8]) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-parser-preview-{}-{}.log",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(std::fs::write(&path, bytes));
        let reader = must(PositionedReader::open(&path, ReadLimits::default()));
        let encoding = must(detect_source_encoding(&reader, EncodingChoice::Detect));
        Self {
            path,
            bytes: bytes.to_vec(),
            reader,
            encoding,
        }
    }

    pub fn input(&self) -> PreviewInput<'_> {
        PreviewInput {
            reader: &self.reader,
            encoding: self.encoding,
            source: SourceId::from_raw(5),
            generation: GENERATION,
            zone: None,
            reference_year: None,
        }
    }

    pub fn try_preview(
        &self,
        profile: &str,
        range: PreviewRange,
        max_records: usize,
    ) -> Result<PreviewOutcome, PreviewError> {
        preview_profile(
            profile,
            &ProfileLimits::default(),
            &self.input(),
            range,
            must(PreviewLimit::new(max_records)),
            &SearchConfig::default(),
            &CancellationToken::new(),
        )
    }

    pub fn preview_with(&self, profile: &str) -> ProfilePreview {
        self.preview_range(profile, PreviewRange::Start, 100)
    }

    pub fn preview_range(
        &self,
        profile: &str,
        range: PreviewRange,
        max_records: usize,
    ) -> ProfilePreview {
        match must(self.try_preview(profile, range, max_records)) {
            PreviewOutcome::Previewed(preview) => preview,
            PreviewOutcome::Cancelled => panic!("nothing cancelled it"),
        }
    }

    /// The text that a span of the source holds.
    pub fn text(&self, span: ByteSpan) -> String {
        let (start, end) = (span.start().get() as usize, span.end().get() as usize);
        let bytes = &self.bytes[start..end];
        decode(self.encoding.encoding, bytes, span.start())
            .text()
            .to_owned()
    }
}
