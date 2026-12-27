//! Each source is read as the user chose, or not at all.

use logsy_app::{LeftOutReason, ReadingChoice, ReadingProblem, Suggested, TimelineStage};
use logsy_parser::BuiltinProfile;

use crate::support::{Bench, row, some, text_in_utc, text_line};

fn text_without_zone() -> ReadingChoice {
    ReadingChoice {
        time_zone: None,
        ..text_in_utc()
    }
}

#[test]
fn no_zone_leaves_events_unplaced_and_a_chosen_zone_places_them() {
    let mut bench = Bench::new();
    let source = bench.log("app.log", &text_line(0, "INFO", "a"), text_without_zone());
    bench.build();
    assert_eq!(bench.timeline().counts().untimed.unplaced, 1);
    assert_eq!(bench.timeline().entry(0).and_then(|e| e.timestamp()), None);

    let zone = ReadingChoice {
        time_zone: Some("+01:00".to_owned()),
        ..text_in_utc()
    };
    assert_eq!(bench.bench().set_reading(source, zone), Ok(()));
    bench.bench().build_timeline_now();
    bench.wait_for_end();
    let at = bench.timeline().entry(0).and_then(|e| e.timestamp());
    assert_eq!(some(at).to_string(), "2026-03-01T08:15:00Z");
}

#[test]
fn year_less_times_need_the_chosen_year() {
    let profile = "schema_version = 1\nname = \"syslog\"\n\
        [timestamp]\npattern = '^(?<timestamp>\\w{3} +\\d+ [\\d:]{8}) '\n\
        format = \"%b %e %H:%M:%S\"\ntimezone = \"UTC\"\n";
    let mut choice = ReadingChoice {
        profile: Some(profile.to_owned()),
        ..ReadingChoice::default()
    };
    let mut bench = Bench::new();
    let source = bench.log("sys.log", "Mar  1 09:15:00 a\n", choice.clone());
    bench.build();
    assert_eq!(bench.timeline().counts().untimed.unplaced, 1);
    choice.reference_year = Some(2024);
    assert_eq!(bench.bench().set_reading(source, choice), Ok(()));
    bench.bench().build_timeline_now();
    bench.wait_for_end();
    let at = bench.timeline().entry(0).and_then(|e| e.timestamp());
    assert_eq!(some(at).to_string(), "2024-03-01T09:15:00Z");
}

#[test]
fn a_source_without_a_usable_choice_is_left_out_with_the_reason() {
    let mut bench = Bench::new();
    let line = text_line(0, "INFO", "a");
    bench.log("read.log", &line, text_in_utc());
    let none = bench.log("none.log", &line, ReadingChoice::default());
    let broken = ReadingChoice {
        profile: Some("schema_version = 9\n".to_owned()),
        ..ReadingChoice::default()
    };
    let broken = bench.log("broken.log", &line, broken);
    let zone = ReadingChoice {
        time_zone: Some("Nowhere/Town".to_owned()),
        ..text_in_utc()
    };
    let zone = bench.log("zone.log", &line, zone);
    bench.build();
    assert_eq!(bench.rows(), [row("read.log", 1)]);
    let left = bench.active().left_out();
    let named: Vec<_> = left.iter().map(|one| (one.source, &*one.label)).collect();
    assert_eq!(
        named,
        [
            (none, "none.log"),
            (broken, "broken.log"),
            (zone, "zone.log")
        ]
    );
    assert!(matches!(
        left[0].reason,
        LeftOutReason::Reading(ReadingProblem::NotChosen)
    ));
    assert!(
        left[1]
            .reason
            .to_string()
            .contains("profile cannot be used")
    );
    assert!(left[2].reason.to_string().contains("Nowhere/Town"));
    assert_eq!(bench.timeline().counts().hidden.source, 0);
}

#[test]
fn nothing_is_applied_from_a_suggestion() {
    let mut bench = Bench::new();
    let source = bench.log(
        "app.log",
        &text_line(0, "INFO", "a"),
        ReadingChoice::default(),
    );
    assert_eq!(bench.bench().suggestion(source), None);
    bench.bench().suggest_reading(source);
    assert_eq!(bench.bench().suggestion(source), Some(&Suggested::Waiting));
    bench.wait("a suggestion", |bench| {
        !matches!(bench.suggestion(source), Some(Suggested::Waiting))
    });
    let Some(Suggested::Ready(suggestion)) = bench.bench().suggestion(source) else {
        panic!("{:?}", bench.bench().suggestion(source));
    };
    assert_eq!(suggestion.profile, Some(BuiltinProfile::GenericText));
    assert!(suggestion.needs_zone);
    let chosen = some(bench.bench().session().source(source)).reading();
    assert_eq!(chosen, &ReadingChoice::default());
    must_stay_waiting(&mut bench);
}

/// Without a chosen profile nothing is built by itself.
fn must_stay_waiting(bench: &mut Bench) {
    assert!(bench.bench().open_timeline().is_ok());
    bench.frames_for_a_while();
    assert_eq!(bench.active().stage(), &TimelineStage::Waiting);
}

#[test]
fn a_suggestion_goes_with_its_source() {
    let mut bench = Bench::new();
    let source = bench.log("app.log", "x\n", ReadingChoice::default());
    bench.bench().suggest_reading(source);
    bench.wait("a suggestion", |bench| {
        matches!(bench.suggestion(source), Some(Suggested::Ready(_)))
    });
    let tab = some(bench.bench().session().active());
    bench.bench().session_mut().close(tab);
    bench.frame();
    assert_eq!(bench.bench().suggestion(source), None);
}
