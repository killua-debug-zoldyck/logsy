use log_gen::{GeneratorConfig, LineEnding};

use crate::support::{generate_bytes, plain_config};

fn counts(bytes: &[u8]) -> (usize, usize) {
    let lf = bytes.iter().filter(|byte| **byte == b'\n').count();
    let crlf = bytes.windows(2).filter(|pair| pair == b"\r\n").count();
    (lf, crlf)
}

fn generate_with(line_ending: LineEnding) -> Vec<u8> {
    generate_bytes(&GeneratorConfig {
        line_ending,
        target_bytes: 16 * 1024,
        ..plain_config()
    })
    .0
}

#[test]
fn lf_output_has_no_carriage_returns() {
    let bytes = generate_with(LineEnding::Lf);
    assert!(!bytes.contains(&b'\r'));
}

#[test]
fn crlf_output_ends_every_line_with_crlf() {
    let (lf, crlf) = counts(&generate_with(LineEnding::CrLf));
    assert_eq!(lf, crlf);
}

#[test]
fn mixed_output_uses_both_terminators() {
    let (lf, crlf) = counts(&generate_with(LineEnding::Mixed));
    assert!(crlf > 0 && crlf < lf, "lf={lf} crlf={crlf}");
}
