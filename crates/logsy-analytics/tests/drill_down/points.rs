use logsy_analytics::{FrozenSources, downsample_extrema, sample_record};
use logsy_model::FileGeneration;

use crate::support::{Log, buckets, inputs, must, profile, samples, took, varied};

#[test]
fn a_downsampled_point_leads_to_its_original_sample() {
    let log = Log::new(&varied(10));
    let (profile, metric) = (profile(), took());
    let logs = [&log];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    let all = samples(&basis.inputs(&live), &metric);
    let drawn = downsample_extrema(&all, buckets(1_000, 1_200, 50));
    assert!(drawn.points().len() < all.len());
    for point in drawn.points() {
        let event = must(sample_record(&basis, &live, point));
        // The record holds the point's value, at the place it says.
        assert!(all.iter().any(|one| one.event == event && one == point));
        assert!(event.span().start() <= point.value_span.start());
    }
}

#[test]
fn a_point_of_a_changed_source_is_refused() {
    let log = Log::new("100 INFO took=1\n101 INFO took=2\n");
    let (profile, metric) = (profile(), took());
    let logs = [&log];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    let point = samples(&basis.inputs(&live), &metric)[0];
    assert_eq!(must(sample_record(&basis, &live, &point)), point.event);

    let mut rotated = live.clone();
    rotated[0].source.generation = FileGeneration::from_raw(1);
    assert!(sample_record(&basis, &rotated, &point).is_err());

    must(std::fs::write(
        &log.path,
        "other text, longer than before\n",
    ));
    let error = sample_record(&basis, &live, &point).expect_err("changed");
    assert!(error.to_string().contains("changed"), "{error}");
}
