use std::fmt::Write;

/// Appends `text` to `out` as a JSON string literal (RFC 8259): quotes and
/// backslashes escaped, control characters below U+0020 written as `\n`,
/// `\r`, `\t` or `\u00XX`, and everything else as UTF-8, so any Unicode
/// text round-trips exactly.
pub(crate) fn push_json_string(out: &mut String, text: &str) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if u32::from(control) < 0x20 => {
                // Writing to a `String` cannot fail.
                let _ = write!(out, "\\u{:04x}", u32::from(control));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::push_json_string;

    fn json(text: &str) -> String {
        let mut out = String::new();
        push_json_string(&mut out, text);
        out
    }

    #[test]
    fn quotes_and_backslashes_are_escaped() {
        assert_eq!(json(r#"C:\logs\"a".log"#), r#""C:\\logs\\\"a\".log""#);
    }

    #[test]
    fn control_characters_are_escaped() {
        assert_eq!(json("a\nb\rc\td"), r#""a\nb\rc\td""#);
        assert_eq!(json("\u{0}\u{1}\u{1f}"), r#""\u0000\u0001\u001f""#);
        // DEL and C1 controls are allowed raw in JSON.
        assert_eq!(json("\u{7f}\u{85}"), "\"\u{7f}\u{85}\"");
    }

    #[test]
    fn other_text_is_kept_as_utf8() {
        assert_eq!(
            json("évidence 日志 🔍 \u{2028}"),
            "\"évidence 日志 🔍 \u{2028}\""
        );
        assert_eq!(json(""), "\"\"");
    }
}
