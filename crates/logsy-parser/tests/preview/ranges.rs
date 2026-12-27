use logsy_model::{ByteOffset, CancellationToken, FileGeneration};
use logsy_parser::{
    DEFAULT_PREVIEW_RECORDS, MAX_PREVIEW_RECORDS, PreviewError, PreviewLimit, PreviewOutcome,
    PreviewRange, ProfileLimits, SearchConfig, preview_profile,
};

use crate::support::{GENERATION, Log, PROFILE, must};

fn numbered(lines: u64) -> Log {
    let text: String = (0..lines).map(|n| format!("{n} INFO x\n")).collect();
    Log::new(text.as_bytes())
}

/// The first line of each previewed record.
fn lines(log: &Log, range: PreviewRange, max: usize) -> (Vec<u64>, bool) {
    let preview = log.preview_range(PROFILE, range, max);
    let lines = preview.records.iter().map(|one| one.event.lines().first());
    (lines.collect(), preview.complete)
}

fn from(line: u64, offset: u64, end: Option<u64>) -> PreviewRange {
    PreviewRange::From {
        generation: GENERATION,
        line,
        offset: ByteOffset::new(offset),
        end: end.map(ByteOffset::new),
    }
}

#[test]
fn the_first_records_are_previewed_up_to_the_limit() {
    let log = numbered(5);
    assert_eq!(lines(&log, PreviewRange::Start, 3), (vec![1, 2, 3], false));
    assert_eq!(
        lines(&log, PreviewRange::Start, 5),
        (vec![1, 2, 3, 4, 5], true)
    );
    assert_eq!(lines(&numbered(0), PreviewRange::Start, 5), (vec![], true));
}

#[test]
fn a_range_starts_at_a_chosen_line_and_ends_at_a_byte() {
    let log = numbered(9);
    // Each line has 9 bytes.
    assert_eq!(lines(&log, from(4, 27, None), 2), (vec![4, 5], false));
    assert_eq!(lines(&log, from(8, 63, None), 9), (vec![8, 9], true));
    // Records that begin before the end belong to the range.
    assert_eq!(lines(&log, from(4, 27, Some(45)), 9), (vec![4, 5], true));
    assert_eq!(lines(&log, from(4, 27, Some(46)), 9), (vec![4, 5, 6], true));
    assert_eq!(lines(&log, from(4, 27, Some(27)), 9), (vec![], true));
}

#[test]
fn a_range_of_another_generation_is_stale() {
    let log = numbered(3);
    let range = PreviewRange::From {
        generation: FileGeneration::FIRST,
        line: 1,
        offset: ByteOffset::new(0),
        end: None,
    };
    let refused = log.try_preview(PROFILE, range, 5);
    assert!(
        matches!(
            refused,
            Err(PreviewError::StaleGeneration { given, current })
                if given == FileGeneration::FIRST && current == GENERATION
        ),
        "{refused:?}"
    );
}

#[test]
fn an_unsaved_profile_with_a_mistake_names_its_key_line_and_column() {
    let log = numbered(1);
    let broken = PROFILE.replace("(?<took>", "(?<tok>");
    let Err(PreviewError::Profile(error)) = log.try_preview(&broken, PreviewRange::Start, 5) else {
        panic!("accepted");
    };
    assert_eq!(error.key(), "fields[0].pattern");
    let at = must(error.location().ok_or("no location"));
    assert_eq!((at.line, at.column), (10, 11));
    let message = PreviewError::Profile(error).to_string();
    assert!(message.contains("line 10, column 11"), "{message}");
}

#[test]
fn a_cancelled_preview_gives_no_records() {
    let log = numbered(3);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let outcome = preview_profile(
        PROFILE,
        &ProfileLimits::default(),
        &log.input(),
        PreviewRange::Start,
        PreviewLimit::default(),
        &SearchConfig::default(),
        &cancel,
    );
    assert!(matches!(must(outcome), PreviewOutcome::Cancelled));
}

#[test]
fn the_number_of_records_is_validated() {
    assert_eq!(PreviewLimit::default().get(), DEFAULT_PREVIEW_RECORDS);
    assert!(PreviewLimit::new(MAX_PREVIEW_RECORDS).is_ok());
    for bad in [0, MAX_PREVIEW_RECORDS + 1] {
        assert!(PreviewLimit::new(bad).is_err());
    }
}
