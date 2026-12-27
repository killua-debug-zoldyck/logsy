//! Record boundaries: every line, or a new record at each timestamped line,
//! with full byte spans.

use std::ops::ControlFlow;

use logsy_index::LineStream;
use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_parser::{GroupingOutcome, group_records};

use crate::support::{TempPath, fixture_profile, group_bytes, must, summary};

const HEAD_1: &str = "2026-01-01 00:00:00.000 ERROR [worker-1] CorrelationId=aa ProcessingTime=1ms Unhandled exception";
const HEAD_2: &str =
    "2026-01-01 00:00:00.100 INFO  [worker-2] CorrelationId=bb ProcessingTime=2ms Done";

#[test]
fn every_line_is_its_own_event_by_default() {
    let grouped = group_bytes(b"a\nbb\r\nccc", &fixture_profile("minimal.toml"));

    assert_eq!(
        summary(&grouped.records),
        [
            ((0, 1), (1, 1), false),
            ((2, 4), (2, 1), false),
            ((6, 9), (3, 1), false),
        ]
    );
    assert_eq!(
        grouped.outcome,
        GroupingOutcome::Completed {
            records: 3,
            lines: 3
        }
    );
}

#[test]
fn a_stack_trace_belongs_to_the_timestamped_line_before_it() {
    let text = format!(
        "{HEAD_1}\nSystem.TimeoutException\n   at A.B() in C:\\a.cs:line 1\n   at C.D()\n{HEAD_2}\n"
    );

    let grouped = group_bytes(text.as_bytes(), &fixture_profile("log-gen-text.toml"));

    let second_start = text.find(HEAD_2).expect("second head") as u64;
    assert_eq!(
        summary(&grouped.records),
        [
            ((0, second_start - 1), (1, 4), false),
            (
                (second_start, second_start + HEAD_2.len() as u64),
                (5, 1),
                false
            ),
        ]
    );
    let first = grouped.records[0].event().span();
    let bytes = &grouped.bytes[first.start().get() as usize..first.end().get() as usize];
    assert!(
        bytes.ends_with(b"   at C.D()"),
        "{}",
        String::from_utf8_lossy(bytes)
    );
}

#[test]
fn crlf_terminators_inside_a_record_are_kept_and_the_last_is_excluded() {
    let text = format!("{HEAD_1}\r\n   at A.B()\r\n{HEAD_2}\r\n");

    let grouped = group_bytes(text.as_bytes(), &fixture_profile("log-gen-text.toml"));

    let first = grouped.records[0].event().span();
    let bytes = &grouped.bytes[first.start().get() as usize..first.end().get() as usize];
    assert_eq!(bytes, format!("{HEAD_1}\r\n   at A.B()").as_bytes());
}

#[test]
fn lines_before_the_first_timestamp_form_one_headless_record() {
    let text = format!("   at Previous.Frame()\n   at Other.Frame()\n{HEAD_2}");

    let grouped = group_bytes(text.as_bytes(), &fixture_profile("log-gen-text.toml"));

    let head = text.find(HEAD_2).expect("head") as u64;
    assert_eq!(
        summary(&grouped.records),
        [
            ((0, head - 1), (1, 2), true),
            ((head, text.len() as u64), (3, 1), false),
        ]
    );
}

#[test]
fn an_empty_source_has_no_records() {
    let grouped = group_bytes(b"", &fixture_profile("log-gen-text.toml"));

    assert!(grouped.records.is_empty());
    assert_eq!(
        grouped.outcome,
        GroupingOutcome::Completed {
            records: 0,
            lines: 0
        }
    );
}

#[test]
fn grouping_stops_when_cancelled_or_asked() {
    let path = TempPath::new("stop");
    must(
        std::fs::write(path.path(), format!("{HEAD_1}\n{HEAD_2}\n")),
        "write",
    );
    let reader = must(
        PositionedReader::open(path.path(), ReadLimits::default()),
        "open",
    );
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "encoding",
    );
    let profile = fixture_profile("log-gen-text.toml");
    let run = |cancel: &CancellationToken, stop_after: usize| {
        let mut stream = must(LineStream::new(&reader, encoding, 4096, 4096), "stream");
        let mut seen = 0;
        let outcome = must(
            group_records(
                &mut stream,
                encoding.encoding,
                &profile,
                SourceId::from_raw(1),
                FileGeneration::FIRST,
                cancel,
                |_| {
                    seen += 1;
                    if seen >= stop_after {
                        ControlFlow::Break(())
                    } else {
                        ControlFlow::Continue(())
                    }
                },
            ),
            "group",
        );
        (outcome, seen)
    };

    let cancelled = CancellationToken::new();
    cancelled.cancel();
    assert_eq!(run(&cancelled, usize::MAX), (GroupingOutcome::Cancelled, 0));
    assert_eq!(
        run(&CancellationToken::new(), 1),
        (GroupingOutcome::Stopped, 1)
    );
}
