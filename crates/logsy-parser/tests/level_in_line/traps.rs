//! Words that look like levels and are none. A wrong colour misleads, so a
//! line in doubt has no level.

use crate::support::level;

#[track_caller]
fn check(lines: &[&str]) {
    for line in lines {
        assert_eq!(level(line), None, "{line}");
    }
}

#[test]
fn a_word_of_the_message_is_no_level() {
    check(&[
        "no error found",
        "2025-01-01 12:00:00 no error found",
        "2025-01-01 12:00:00 NO ERROR FOUND",
        "2025-01-01 12:00:00 Last SQL ERROR was 5",
        "the server returned ERROR and stopped",
        "Something failed. ERROR follows",
        "The call failed (ERROR 5)",
        "Error handling is enabled",
        "Warning: this is a sentence",
        "error: lower case without brackets",
        "everything is fine",
        "<error>an element</error>",
        "failed (error)",
        "",
        "   ",
    ]);
}

#[test]
fn only_whole_words_count() {
    check(&[
        "2025-01-01 12:00:00 [DEBUGVERBOSE] text",
        "2025-01-01 12:00:00 [ERRORS] text",
        "2025-01-01 12:00:00 TERROR text",
        "2025-01-01 12:00:00 ERROR_CODE 5",
        "2025-01-01 12:00:00 ERROR5 text",
        "2025-01-01 12:00:00 ERROR-5 text",
        "2025-01-01 12:00:00 ERROR.log was opened",
        "2025-01-01 12:00:00 0 ERROR(S)",
        "2025-01-01 12:00:00 PRE-ERROR text",
        r"C:\logs\ERROR\app.log",
        "/var/log/ERROR was opened",
        "2025-01-01 12:00:00 ÉERROR text",
        "2025-01-01 12:00:00 ERRORÉ text",
        "[error-log] text",
        "[an error] text",
        "[error in text]",
    ]);
}

#[test]
fn single_letters_never_count() {
    check(&[
        "01-01 12:00:00.000  1234  1234 E AndroidRuntime: x",
        "[E] text",
        "[i] text",
        "level=E",
        "V 12:00:00",
        "A F W D",
    ]);
}

#[test]
fn an_index_and_a_value_are_no_level() {
    check(&[
        "levels[error] = 5",
        "levels_[ERROR] = 5",
        "set_level(ERROR)",
        "state=ERROR text",
        r#"{"state":"ERROR"}"#,
        "status:ERROR",
        "sublevel_x=ERROR",
        "ERROR=5",
    ]);
}

#[test]
fn behind_an_unknown_level_a_word_without_brackets_does_not_count() {
    check(&["12:00:00 [DEBUGVERBOSE] Store.Cache ERROR rate is 5"]);
}
