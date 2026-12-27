use std::fmt::Write;

use crate::civil_time::write_timestamp;
use crate::config::{GeneratorConfig, LineEnding};
use crate::encoder::Encoder;
use crate::rng::Rng;
use crate::vocabulary::{CLASSES, EXCEPTIONS, MESSAGES, METHODS, PADDING, SEVERITIES};

/// Ground truth about one generated record.
pub(crate) struct RecordOutcome {
    pub(crate) physical_lines: u64,
    pub(crate) malformed: bool,
    pub(crate) out_of_order: bool,
}

enum Shape {
    Normal,
    Multiline,
    LongLine,
    Malformed(Malformation),
}

#[derive(Clone, Copy)]
enum Malformation {
    MissingTimestamp,
    ImpossibleTimestamp,
    InvalidEncoding,
    EmbeddedNul,
}

const MALFORMATIONS: [Malformation; 4] = [
    Malformation::MissingTimestamp,
    Malformation::ImpossibleTimestamp,
    Malformation::InvalidEncoding,
    Malformation::EmbeddedNul,
];

/// Writes one logical event for the in-order clock value `in_order_ms` into
/// `encoder`. `line` is scratch space reused between records.
pub(crate) fn write_record(
    rng: &mut Rng,
    config: &GeneratorConfig,
    in_order_ms: u64,
    encoder: &mut Encoder,
    line: &mut String,
) -> RecordOutcome {
    let shape = choose_shape(rng, config);
    let out_of_order = rng.chance(config.out_of_order_per_mille);
    let timestamp = if out_of_order {
        let shift = 1 + rng.below(u64::from(config.out_of_order_max_ms));
        in_order_ms.saturating_sub(shift)
    } else {
        in_order_ms
    };

    line.clear();
    let malformation = match shape {
        Shape::Malformed(malformation) => Some(malformation),
        _ => None,
    };
    let severity = match shape {
        Shape::Multiline => "ERROR",
        _ => choose_severity(rng),
    };
    match malformation {
        Some(Malformation::MissingTimestamp) => {}
        Some(Malformation::ImpossibleTimestamp) => {
            write_timestamp(line, timestamp, true);
            line.push(' ');
        }
        _ => {
            write_timestamp(line, timestamp, false);
            line.push(' ');
        }
    }
    let _ = write!(
        line,
        "{severity:<5} [worker-{}] CorrelationId={:016x} ProcessingTime={}ms ",
        1 + rng.below(8),
        rng.next_u64(),
        rng.below(2_000)
    );
    let message = match shape {
        Shape::Multiline => "Unhandled exception",
        _ => rng.pick(&MESSAGES).copied().unwrap_or_default(),
    };

    match malformation {
        Some(Malformation::InvalidEncoding) => {
            encoder.push_str(line);
            encoder.push_invalid();
            encoder.push_str(message);
        }
        Some(Malformation::EmbeddedNul) => {
            line.push_str(message);
            line.push('\0');
            line.push_str(message);
            encoder.push_str(line);
        }
        _ => {
            line.push_str(message);
            if matches!(shape, Shape::LongLine) {
                pad_line(line, config.long_line_bytes);
            }
            encoder.push_str(line);
        }
    }
    end_line(rng, config.line_ending, encoder);

    let mut physical_lines = 1;
    if matches!(shape, Shape::Multiline) {
        physical_lines += write_stack_trace(rng, config.line_ending, encoder, line);
    }
    RecordOutcome {
        physical_lines,
        malformed: malformation.is_some(),
        out_of_order,
    }
}

fn choose_shape(rng: &mut Rng, config: &GeneratorConfig) -> Shape {
    let roll = rng.below(1000);
    let malformed = u64::from(config.malformed_per_mille);
    let multiline = malformed + u64::from(config.multiline_per_mille);
    let long_line = multiline + u64::from(config.long_line_per_mille);
    if roll < malformed {
        let malformation = rng
            .pick(&MALFORMATIONS)
            .copied()
            .unwrap_or(Malformation::MissingTimestamp);
        Shape::Malformed(malformation)
    } else if roll < multiline {
        Shape::Multiline
    } else if roll < long_line {
        Shape::LongLine
    } else {
        Shape::Normal
    }
}

fn choose_severity(rng: &mut Rng) -> &'static str {
    let mut roll = rng.below(100);
    for (severity, weight) in SEVERITIES {
        if roll < weight {
            return severity;
        }
        roll -= weight;
    }
    "INFO"
}

fn pad_line(line: &mut String, min_bytes: u32) {
    let min_bytes = usize::try_from(min_bytes).unwrap_or(usize::MAX);
    line.push_str(" payload=");
    while line.len() < min_bytes {
        line.push_str(PADDING);
    }
}

/// Writes the exception line and 2 to 8 frames; returns the lines written.
fn write_stack_trace(
    rng: &mut Rng,
    line_ending: LineEnding,
    encoder: &mut Encoder,
    line: &mut String,
) -> u64 {
    line.clear();
    line.push_str("System.");
    line.push_str(rng.pick(&EXCEPTIONS).copied().unwrap_or_default());
    encoder.push_str(line);
    end_line(rng, line_ending, encoder);

    let frames = 2 + rng.below(7);
    for _ in 0..frames {
        let class = rng.pick(&CLASSES).copied().unwrap_or_default();
        let method = rng.pick(&METHODS).copied().unwrap_or_default();
        line.clear();
        let _ = write!(
            line,
            "   at Logsy.Synthetic.{class}.{method}() in C:\\src\\{class}.cs:line {}",
            1 + rng.below(500)
        );
        encoder.push_str(line);
        end_line(rng, line_ending, encoder);
    }
    1 + frames
}

fn end_line(rng: &mut Rng, line_ending: LineEnding, encoder: &mut Encoder) {
    // Draw only for mixed endings, so LF and CRLF output carry the same text.
    let use_crlf = line_ending == LineEnding::Mixed && rng.chance(500);
    encoder.end_line(line_ending, use_crlf);
}
