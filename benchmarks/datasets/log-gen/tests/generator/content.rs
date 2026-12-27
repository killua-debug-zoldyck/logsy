use log_gen::GeneratorConfig;

use crate::support::{generate_text, plain_config};

#[test]
fn records_carry_severity_correlation_id_and_processing_time() {
    let (text, _) = generate_text(&plain_config());
    for line in text.lines() {
        assert!(
            ["TRACE", "DEBUG", "INFO ", "WARN ", "ERROR", "FATAL"]
                .iter()
                .any(|level| line.get(24..29) == Some(level)),
            "line: {line}"
        );
        assert!(line.contains(" CorrelationId="), "line: {line}");
        assert!(line.contains("ms "), "line: {line}");
    }
}

#[test]
fn multiline_records_are_an_error_line_followed_by_a_stack_trace() {
    let (text, summary) = generate_text(&GeneratorConfig {
        multiline_per_mille: 1000,
        target_bytes: 1,
        ..plain_config()
    });
    let lines: Vec<&str> = text.lines().collect();

    assert_eq!(summary.records, 1);
    assert!(lines[0].contains(" ERROR "), "first line: {}", lines[0]);
    assert!(lines[1].starts_with("System."), "second line: {}", lines[1]);
    assert!(lines.len() >= 3);
    assert!(lines[2..].iter().all(|line| line.starts_with("   at ")));
}
