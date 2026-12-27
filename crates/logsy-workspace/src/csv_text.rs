/// Characters that make a spreadsheet read a cell as a formula, or skip to
/// one: `= + - @`, their full-width forms, tab and line breaks. The
/// apostrophe is here so that removing one always gives the original.
const GUARDED_STARTS: [char; 12] = [
    '=', '+', '-', '@', '\u{ff1d}', '\u{ff0b}', '\u{ff0d}', '\u{ff20}', '\t', '\r', '\n', '\'',
];

/// One CSV record being written (RFC 4180): fields separated by commas,
/// quoted where needed, ended by CRLF.
#[derive(Default)]
pub(crate) struct CsvRow {
    text: String,
    fields: usize,
}

impl CsvRow {
    /// A field that Logsy names or computes itself and that needs no
    /// quoting: a column name, a number, a time.
    pub(crate) fn plain(&mut self, value: impl std::fmt::Display) -> &mut Self {
        self.separate();
        self.text.push_str(&value.to_string());
        self
    }

    /// A float in the shortest form that reads back to the same value.
    pub(crate) fn float(&mut self, value: f64) -> &mut Self {
        self.plain(format_args!("{value:?}"))
    }

    /// A field for a value that does not exist: empty, which is not zero.
    pub(crate) fn empty(&mut self) -> &mut Self {
        self.separate();
        self
    }

    /// Text from a log, a path or the user. Text that a spreadsheet would run
    /// as a formula gets an apostrophe in front, which spreadsheets take as
    /// "this is text". Quoting does not prevent it, because a spreadsheet
    /// removes the quotes before it looks.
    ///
    /// Any text that starts with an apostrophe gets one as well, so a reader
    /// recovers the original by dropping one leading apostrophe. Plain
    /// numbers such as `-5` are safe and stay as they are.
    pub(crate) fn text(&mut self, value: &str) -> &mut Self {
        self.separate();
        let guard = value.starts_with(GUARDED_STARTS) && !is_plain_number(value);
        let quote = value.contains(['"', ',', '\r', '\n']);
        if quote {
            self.text.push('"');
        }
        if guard {
            self.text.push('\'');
        }
        if quote {
            self.text.push_str(&value.replace('"', "\"\""));
            self.text.push('"');
        } else {
            self.text.push_str(value);
        }
        self
    }

    /// The finished record.
    pub(crate) fn finish(mut self) -> String {
        self.text.push_str("\r\n");
        self.text
    }

    fn separate(&mut self) {
        if self.fields > 0 {
            self.text.push(',');
        }
        self.fields += 1;
    }
}

/// Whether `value` is nothing but a decimal number, with a sign, a fraction
/// and an exponent at most.
fn is_plain_number(value: &str) -> bool {
    value
        .bytes()
        .all(|byte| byte.is_ascii_digit() || b"+-.eE".contains(&byte))
        && value.parse::<f64>().is_ok()
}
