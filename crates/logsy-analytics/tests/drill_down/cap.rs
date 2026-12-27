use logsy_analytics::{
    ChartPart, DEFAULT_DRILL_DOWN_CAP, DrillDownCap, DrillDownOutcome, FrozenSources,
    MAX_DRILL_DOWN_CAP, drill_down,
};
use logsy_model::CancellationToken;
use logsy_parser::SearchConfig;

use crate::support::{Log, drill, inputs, lines, must, profile, range};

const ALL: fn() -> ChartPart<'static> = || ChartPart::Events {
    time: range(0, 1_000),
    severity: None,
    query: None,
};

#[test]
fn the_list_is_cut_at_the_cap_and_the_full_count_given() {
    let (a, b) = (
        Log::new("1 INFO\n2 INFO\n3 INFO\n"),
        Log::new("1 INFO\n2 INFO\n"),
    );
    let profile = profile();
    let logs = [&a, &b];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    let DrillDownOutcome::Found(found) = drill(&basis, &live, &ALL(), 5, 4) else {
        panic!("not found");
    };
    assert_eq!(lines(&found), [(1, 1), (1, 2), (1, 3), (2, 1)]);
    assert_eq!(found.total, 5);
    let notice = must(found.notice().ok_or("no notice"));
    assert_eq!((notice.shown, notice.total), (4, 5));
    assert!(notice.to_string().contains("4 of 5 records"), "{notice}");
}

#[test]
fn the_cap_is_validated() {
    assert_eq!(DrillDownCap::default().get(), DEFAULT_DRILL_DOWN_CAP);
    assert!(DrillDownCap::new(MAX_DRILL_DOWN_CAP).is_ok());
    for bad in [0, MAX_DRILL_DOWN_CAP + 1] {
        assert!(DrillDownCap::new(bad).is_err());
    }
}

#[test]
fn a_cancelled_drill_down_returns_nothing() {
    let log = Log::new("1 INFO\n");
    let profile = profile();
    let logs = [&log];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let outcome = drill_down(
        &basis,
        &live,
        &ALL(),
        1,
        DrillDownCap::default(),
        &SearchConfig::default(),
        &cancel,
    );
    assert!(matches!(must(outcome), DrillDownOutcome::Cancelled));
}
