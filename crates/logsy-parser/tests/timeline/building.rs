use logsy_parser::Placement::{InOrder, OutOfOrder, Untimed};
use logsy_parser::Severity::{Error, Info, Warning};
use logsy_parser::{MAX_TIMELINE_SOURCES, TimelineConfig, TimelineFilter, build_timeline};

use logsy_model::CancellationToken;

use crate::support::{Log, build, must, rows, texts};

#[test]
fn events_of_several_sources_are_one_list_by_time() {
    let a = Log::new(1, "100 INFO a1\n103 ERROR a2\n");
    let b = Log::new(2, "101 WARN b1\n103 INFO b2\n104 INFO b3\n");
    let logs = [&a, &b];
    let timeline = build(&logs, &TimelineFilter::default());
    assert_eq!(
        rows(&timeline),
        [
            (1, Some(100), InOrder, Some(Info)),
            (2, Some(101), InOrder, Some(Warning)),
            // Equal times: the order of the sources.
            (1, Some(103), InOrder, Some(Error)),
            (2, Some(103), InOrder, Some(Info)),
            (2, Some(104), InOrder, Some(Info)),
        ]
    );
    assert_eq!(
        texts(&logs, &timeline),
        [
            "100 INFO a1",
            "101 WARN b1",
            "103 ERROR a2",
            "103 INFO b2",
            "104 INFO b3"
        ]
    );
    let first = must(timeline.entry(0).ok_or("no entry"));
    assert_eq!(timeline.label(first), "log-1");
    assert_eq!(timeline.entry(5), None);
}

#[test]
fn a_late_event_stands_at_its_true_time_and_is_flagged() {
    // The reorder window is 5 s: 101 comes back 99 s behind its source, long
    // after the merge has passed that time.
    let a = Log::new(1, "100 INFO a1\n200 INFO a2\n101 INFO late\n300 INFO a4\n");
    let b = Log::new(2, "102 INFO b1\n150 INFO b2\n400 INFO b3\n");
    let logs = [&a, &b];
    let timeline = build(&logs, &TimelineFilter::default());
    assert_eq!(
        texts(&logs, &timeline),
        [
            "100 INFO a1",
            "101 INFO late",
            "102 INFO b1",
            "150 INFO b2",
            "200 INFO a2",
            "300 INFO a4",
            "400 INFO b3"
        ]
    );
    assert_eq!(rows(&timeline)[1].2, OutOfOrder);
    assert_eq!(timeline.counts().out_of_order, 1);
}

#[test]
fn an_event_without_a_time_follows_the_one_before_it() {
    let a = Log::new(1, "head\n100 INFO a1\nstray\n105 INFO a2\n");
    let b = Log::new(2, "100 INFO b1\n103 INFO b2\n");
    let logs = [&a, &b];
    let timeline = build(&logs, &TimelineFilter::default());
    assert_eq!(
        texts(&logs, &timeline),
        [
            "head",
            "100 INFO a1",
            "stray",
            "100 INFO b1",
            "103 INFO b2",
            "105 INFO a2"
        ]
    );
    let placed: Vec<_> = rows(&timeline).iter().map(|row| (row.1, row.2)).collect();
    assert_eq!(placed[0], (None, Untimed));
    assert_eq!(placed[2], (None, Untimed));
}

#[test]
fn untimed_events_are_counted_by_reason() {
    // "x9" matches the pattern but is not a number of seconds.
    let a = Log::new(1, "100 INFO a1\nno time\nx9 INFO bad\nstill none\n");
    let timeline = build(&[&a], &TimelineFilter::default());
    let counts = timeline.counts();
    assert_eq!(counts.events, 4);
    assert_eq!(counts.shown, 4);
    assert_eq!(counts.untimed.missing, 2);
    assert_eq!(counts.untimed.invalid, 1);
    assert_eq!(counts.untimed.unplaced, 0);
}

#[test]
fn a_stack_trace_is_one_entry_with_all_its_lines() {
    let log = Log::grouped(1, "100 ERROR boom\n  at one\n  at two\n101 INFO next\n");
    let timeline = build(&[&log], &TimelineFilter::default());
    assert_eq!(timeline.len(), 2);
    let trace = must(timeline.entry(0).ok_or("no entry"));
    assert_eq!(log.text(trace), "100 ERROR boom\n  at one\n  at two");
    assert_eq!(trace.event().lines().first(), 1);
    assert_eq!(trace.event().lines().last(), 3);
}

#[test]
fn a_severity_that_is_missing_or_unknown_is_no_severity() {
    let log = Log::new(1, "100 LOUD a\n101 x\n");
    let severities: Vec<_> = rows(&build(&[&log], &TimelineFilter::default()))
        .iter()
        .map(|row| row.3)
        .collect();
    assert_eq!(severities, [None, None]);
}

#[test]
fn no_sources_and_empty_sources_make_an_empty_timeline() {
    assert!(build(&[], &TimelineFilter::default()).is_empty());
    let empty = Log::new(1, "");
    let timeline = build(&[&empty], &TimelineFilter::default());
    assert!(timeline.is_empty());
    assert_eq!(timeline.reports().len(), 1);
}

#[test]
fn a_cancelled_build_gives_no_timeline() {
    let log = Log::new(1, &"100 INFO a\n".repeat(50_000));
    let inputs = [log.input()];
    let cancel = CancellationToken::new();
    let build = |cancel: &CancellationToken, on_progress: &mut dyn FnMut()| {
        must(build_timeline(
            &inputs,
            &TimelineFilter::default(),
            &TimelineConfig::default(),
            cancel,
            |_| on_progress(),
        ))
    };
    // Cancelled while it runs.
    let outcome = build(&cancel, &mut || cancel.cancel());
    assert!(matches!(outcome, logsy_parser::TimelineOutcome::Cancelled));
    // Cancelled before it starts.
    let outcome = build(&cancel, &mut || panic!("it ran"));
    assert!(matches!(outcome, logsy_parser::TimelineOutcome::Cancelled));
}

#[test]
fn progress_grows_to_the_length_of_all_sources() {
    let a = Log::new(1, &"100 INFO a\n".repeat(5_000));
    let b = Log::new(2, &"100 INFO b\n".repeat(5_000));
    let total = must(a.reader.current_len()) + must(b.reader.current_len());
    let mut seen = Vec::new();
    let built = build_timeline(
        &[a.input(), b.input()],
        &TimelineFilter::default(),
        &TimelineConfig::default(),
        &CancellationToken::new(),
        |progress| seen.push((progress.read_bytes, progress.total_bytes)),
    );
    must(built);
    assert!(seen.len() > 2, "{seen:?}");
    assert!(seen.is_sorted());
    assert!(seen.iter().all(|(read, of)| read <= of && *of == total));
    assert_eq!(seen.last(), Some(&(total, total)));
}

#[test]
fn progress_counts_bytes_read_also_where_events_are_re_sorted() {
    // Each pair of lines is in the wrong order, within the reorder window.
    let text: String = (0..3_000)
        .map(|n| format!("{:04} INFO x\n", n ^ 1))
        .collect();
    let log = Log::new(1, &text);
    let mut seen = Vec::new();
    must(build_timeline(
        &[log.input()],
        &TimelineFilter::default(),
        &TimelineConfig::default(),
        &CancellationToken::new(),
        |progress| seen.push(progress.read_bytes),
    ));
    // After 1024 events: the first 1024 lines, without the last terminator.
    assert_eq!(seen.first(), Some(&(1_024 * 12 - 1)));
}

#[test]
fn too_many_sources_and_one_source_twice_are_refused() {
    let log = Log::new(1, "100 INFO a\n");
    let refused = |inputs: &[_]| {
        build_timeline(
            inputs,
            &TimelineFilter::default(),
            &TimelineConfig::default(),
            &CancellationToken::new(),
            |_| {},
        )
        .expect_err("refused")
        .to_string()
    };
    let twice = refused(&[log.input(), log.input()]);
    assert!(twice.contains("more than once"), "{twice}");
    let many = refused(&vec![log.input(); MAX_TIMELINE_SOURCES + 1]);
    assert!(many.contains(&MAX_TIMELINE_SOURCES.to_string()), "{many}");
}
