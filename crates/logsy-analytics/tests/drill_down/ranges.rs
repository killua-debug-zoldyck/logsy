use logsy_analytics::count_events;
use logsy_model::CancellationToken;
use logsy_parser::{
    SearchConfig, TimelineConfig, TimelineFilter, TimelineInput, TimelineOutcome, build_timeline,
};

use crate::support::{Log, at, buckets, inputs, must, profile, varied};

#[test]
fn selected_buckets_become_one_stretch_of_time() {
    let buckets = buckets(100, 125, 10);
    let bounds = |range| {
        let range = buckets.time_range(range);
        range.map(|range| (range.start(), range.end()))
    };
    assert_eq!(bounds(0..1), Some((at(100), at(110))));
    assert_eq!(bounds(0..2), Some((at(100), at(120))));
    // The last bucket is cut at the end of the range.
    assert_eq!(bounds(1..3), Some((at(110), at(125))));
    assert_eq!(bounds(1..1), None);
    assert_eq!(bounds(1..4), None);
    let (late, early) = (2, 1);
    assert_eq!(bounds(late..early), None);
}

#[test]
fn a_selection_of_the_chart_is_the_time_filter_of_the_timeline() {
    let log = Log::new(&varied(11));
    let profile = profile();
    let logs = [&log];
    let live = inputs(&logs, &profile);
    let buckets = buckets(1_000, 1_200, 30);
    let never = CancellationToken::new();
    let (chart, _) = count_events(
        &live,
        buckets,
        &[],
        &SearchConfig::default(),
        &never,
        |_| {},
    );
    for (first, last) in [(0, 1), (2, 5), (6, 7)] {
        let filter = TimelineFilter {
            time: buckets.time_range(first..last),
            ..TimelineFilter::default()
        };
        let input = TimelineInput {
            source: live[0],
            label: "log",
        };
        let built = build_timeline(
            &[input],
            &filter,
            &TimelineConfig::default(),
            &never,
            |_| {},
        );
        let TimelineOutcome::Built(timeline) = must(built) else {
            panic!("nothing cancelled it");
        };
        let expected: u64 = chart.buckets()[first..last]
            .iter()
            .map(|one| one.total())
            .sum();
        assert!(expected > 0);
        assert_eq!(timeline.len() as u64, expected);
    }
}
