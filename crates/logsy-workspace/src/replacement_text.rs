use logsy_io::SourceEncoding;

/// `text` in a source's encoding, so that a redacted record is still text in
/// the encoding of the rest of it.
pub(crate) fn encode(encoding: SourceEncoding, text: &str) -> Vec<u8> {
    match encoding {
        SourceEncoding::Utf8 => text.as_bytes().to_vec(),
        SourceEncoding::Utf16Le => text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        SourceEncoding::Utf16Be => text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
    }
}
