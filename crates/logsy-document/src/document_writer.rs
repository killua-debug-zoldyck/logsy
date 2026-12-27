use std::fmt::Write;

use crate::SCHEMA_VERSION_KEY;

/// Writes a document that [`read_document`](crate::read_document) reads back
/// unchanged, one key per line.
///
/// Keys and table names come from Logsy's own schemas and must be bare TOML
/// keys (ASCII letters, digits, `_` and `-`).
#[derive(Clone, Debug)]
pub struct DocumentWriter {
    text: String,
}

impl DocumentWriter {
    /// A document of schema `version`.
    pub fn new(version: u32) -> Self {
        let mut document = Self {
            text: String::new(),
        };
        document.integer(SCHEMA_VERSION_KEY, i64::from(version));
        document
    }

    /// Starts the table `[name]`; the keys written next belong to it.
    pub fn table(&mut self, name: &'static str) {
        self.line(format_args!("\n[{name}]"));
    }

    /// Starts the next table of the array `[[name]]`; the keys written next
    /// belong to it.
    pub fn array_item(&mut self, name: &'static str) {
        self.line(format_args!("\n[[{name}]]"));
    }

    /// Writes a string, any characters included.
    pub fn string(&mut self, key: &'static str, value: &str) {
        let quoted = toml_string(value);
        self.line(format_args!("{key} = {quoted}"));
    }

    /// Writes a boolean.
    pub fn boolean(&mut self, key: &'static str, value: bool) {
        self.line(format_args!("{key} = {value}"));
    }

    /// Writes an integer.
    pub fn integer(&mut self, key: &'static str, value: i64) {
        self.line(format_args!("{key} = {value}"));
    }

    /// Writes a float, in the shortest form that reads back to the same
    /// bits.
    pub fn float(&mut self, key: &'static str, value: f64) {
        // `Debug` always writes a fraction or an exponent, which TOML needs to
        // tell a float from an integer.
        self.line(format_args!("{key} = {value:?}"));
    }

    /// Writes an array of floats, as [`float`](Self::float) does each.
    pub fn floats(&mut self, key: &'static str, values: &[f64]) {
        self.line(format_args!("{key} = {values:?}"));
    }

    /// The finished text.
    pub fn finish(self) -> String {
        self.text
    }

    fn line(&mut self, content: std::fmt::Arguments<'_>) {
        // Writing to a `String` cannot fail.
        let _ = writeln!(self.text, "{content}");
    }
}

/// `text` as a TOML basic string: the quote, the backslash and the control
/// characters TOML forbids are escaped; everything else is written as it is.
/// For a value written into a document's text in place, as
/// [`DocumentWriter::string`] writes one.
pub fn toml_string(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            control if control.is_control() => {
                // Control characters are all below U+00A0.
                let _ = write!(quoted, "\\u{:04X}", u32::from(control));
            }
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}
