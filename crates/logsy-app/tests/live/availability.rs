use std::io;
use std::path::PathBuf;

use logsy_app::Availability;
use logsy_io::{
    FollowEvent, MonitorReport, ReadError, ReconcileOutcome, ResetReason, SourceStatus,
};

use crate::support::{Live, SOURCE, at};

fn succeeded(events: u32) -> MonitorReport {
    MonitorReport {
        source: SOURCE,
        result: Ok(ReconcileOutcome {
            events,
            changed: events > 0,
            budget_exhausted: false,
        }),
        status: SourceStatus::Connected,
    }
}

fn failed(status: SourceStatus) -> MonitorReport {
    MonitorReport {
        source: SOURCE,
        result: Err(ReadError::Metadata {
            path: PathBuf::from("app.log"),
            source: io::Error::other("the network path was not found"),
        }),
        status,
    }
}

#[test]
fn a_disconnected_source_keeps_the_view_as_it_was() {
    let mut live = Live::with("one\ntwo\n");
    live.pause(at(0, 1, 0));
    live.append("three\n");
    for status in [
        SourceStatus::Retrying { failures: 2 },
        SourceStatus::Disconnected { failures: 5 },
    ] {
        live.source.view_mut().record(&failed(status));
        let view = live.source.view();
        assert_eq!(view.availability(), Availability::Unreachable(status));
        assert_eq!(view.new_lines(), 1);
        assert_eq!(
            view.anchor().map(|anchor| anchor.position),
            Some(at(0, 1, 0))
        );
    }
    // Resuming still works: the latest line that was read.
    let latest = live.source.view_mut().resume();
    assert_eq!(latest.map(|line| line.position), Some(at(0, 3, 8)));
    live.source.view_mut().record(&succeeded(0));
    assert_eq!(live.source.view().availability(), Availability::Live);
}

#[test]
fn a_missing_path_is_reported_until_the_file_is_found_again() {
    let mut live = Live::with("one\n");
    live.event(&FollowEvent::Missing);
    // The report of the same reconcile, which passed that event on.
    live.source.view_mut().record(&succeeded(1));
    assert_eq!(live.source.view().availability(), Availability::Missing);
    assert_eq!(live.latest(), Some((1, 0, false)));

    // The next one found the path again and nothing new.
    live.source.view_mut().record(&succeeded(0));
    assert_eq!(live.source.view().availability(), Availability::Live);
}

#[test]
fn new_bytes_an_idle_poll_or_a_new_file_end_a_missing_path() {
    for ending in 0..3 {
        let mut live = Live::with("one\n");
        live.event(&FollowEvent::Missing);
        match ending {
            0 => live.append("two\n"),
            1 => live.event(&FollowEvent::Idle { held_back: 0 }),
            _ => live.reset(ResetReason::Replaced),
        }
        assert_eq!(live.source.view().availability(), Availability::Live);
    }
}

#[test]
fn a_report_about_another_source_is_ignored() {
    let mut live = Live::new();
    let mut report = failed(SourceStatus::Retrying { failures: 1 });
    report.source = logsy_model::SourceId::from_raw(99);
    live.source.view_mut().record(&report);
    assert_eq!(live.source.view().availability(), Availability::Live);
}
