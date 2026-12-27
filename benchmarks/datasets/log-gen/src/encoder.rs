use crate::config::{Encoding, LineEnding};

/// Encodes record text into the output encoding, one record at a time.
pub(crate) struct Encoder {
    encoding: Encoding,
    bytes: Vec<u8>,
    last_terminator_len: usize,
}

impl Encoder {
    pub(crate) fn new(encoding: Encoding) -> Self {
        Self {
            encoding,
            bytes: Vec::new(),
            last_terminator_len: 0,
        }
    }

    /// The byte order mark for the encoding, if it has one.
    pub(crate) fn byte_order_mark(&self) -> &'static [u8] {
        match self.encoding {
            Encoding::Utf8 => &[],
            Encoding::Utf8Bom => &[0xEF, 0xBB, 0xBF],
            Encoding::Utf16Le => &[0xFF, 0xFE],
            Encoding::Utf16Be => &[0xFE, 0xFF],
        }
    }

    pub(crate) fn push_str(&mut self, text: &str) {
        match self.encoding {
            Encoding::Utf8 | Encoding::Utf8Bom => self.bytes.extend_from_slice(text.as_bytes()),
            Encoding::Utf16Le => {
                for unit in text.encode_utf16() {
                    self.bytes.extend_from_slice(&unit.to_le_bytes());
                }
            }
            Encoding::Utf16Be => {
                for unit in text.encode_utf16() {
                    self.bytes.extend_from_slice(&unit.to_be_bytes());
                }
            }
        }
    }

    /// Appends a sequence that is invalid in the output encoding: a lone
    /// `0xFF` byte in UTF-8, an unpaired high surrogate in UTF-16.
    pub(crate) fn push_invalid(&mut self) {
        const UNPAIRED_SURROGATE: u16 = 0xD800;
        match self.encoding {
            Encoding::Utf8 | Encoding::Utf8Bom => self.bytes.push(0xFF),
            Encoding::Utf16Le => self
                .bytes
                .extend_from_slice(&UNPAIRED_SURROGATE.to_le_bytes()),
            Encoding::Utf16Be => self
                .bytes
                .extend_from_slice(&UNPAIRED_SURROGATE.to_be_bytes()),
        }
    }

    /// Ends a line. `use_crlf` decides the terminator when the line ending
    /// is [`LineEnding::Mixed`].
    pub(crate) fn end_line(&mut self, line_ending: LineEnding, use_crlf: bool) {
        let terminator = match line_ending {
            LineEnding::Lf => "\n",
            LineEnding::CrLf => "\r\n",
            LineEnding::Mixed if use_crlf => "\r\n",
            LineEnding::Mixed => "\n",
        };
        let before = self.bytes.len();
        self.push_str(terminator);
        self.last_terminator_len = self.bytes.len() - before;
    }

    /// Removes the terminator of the last line ended.
    pub(crate) fn drop_last_terminator(&mut self) {
        let keep = self.bytes.len().saturating_sub(self.last_terminator_len);
        self.bytes.truncate(keep);
        self.last_terminator_len = 0;
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub(crate) fn clear(&mut self) {
        self.bytes.clear();
        self.last_terminator_len = 0;
    }
}
