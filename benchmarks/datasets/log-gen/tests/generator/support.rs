//! Shared helpers for generator tests.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use log_gen::{GenerationSummary, GeneratorConfig, generate};

/// A small configuration with every optional feature off, so each test turns
/// on only what it checks.
pub fn plain_config() -> GeneratorConfig {
    GeneratorConfig {
        target_bytes: 4 * 1024,
        multiline_per_mille: 0,
        long_line_per_mille: 0,
        malformed_per_mille: 0,
        out_of_order_per_mille: 0,
        ..GeneratorConfig::default()
    }
}

pub fn generate_bytes(config: &GeneratorConfig) -> (Vec<u8>, GenerationSummary) {
    let mut output = Vec::new();
    let summary = generate(config, &mut output)
        .unwrap_or_else(|error| panic!("generation should succeed: {error}"));
    (output, summary)
}

/// Output decoded as UTF-8, for configurations that produce valid UTF-8.
pub fn generate_text(config: &GeneratorConfig) -> (String, GenerationSummary) {
    let (bytes, summary) = generate_bytes(config);
    let text = String::from_utf8(bytes).unwrap_or_else(|error| panic!("expected UTF-8: {error}"));
    (text, summary)
}

/// A fresh, empty directory path under the system temp directory. The
/// directory itself is not created.
pub fn fresh_dir(name: &str) -> PathBuf {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "log-gen-test-{}-{name}-{unique}",
        std::process::id()
    ));
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .unwrap_or_else(|error| panic!("cannot clear {}: {error}", dir.display()));
    }
    dir
}
