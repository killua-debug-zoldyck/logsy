//! Redaction: the preview, the redacted export and what must never
//! leak. Built as one test binary so the shared helpers compile once.

mod encodings;
mod export;
mod fail_closed;
mod preview;
mod rules;
mod support;
