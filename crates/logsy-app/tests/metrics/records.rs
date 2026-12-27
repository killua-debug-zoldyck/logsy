//! From a bucket of one series of the Metrics chart to exactly the records
//! of its values.

use logsy_app::RecordsStage;

use crate::metric_support::{MetricsBench, field, forty_minutes_of, metric_line, profile};
use crate::support::{Bench, some};

#[test]
fn a_bucket_of_a_series_lists_the_records_of_its_values_and_no_other() {
    let mut bench = Bench::new();
    let text = [
        (0, "took=1ms"),
        (9, "took=2ms"),
        (10, "took=3ms"),
        (11, "none"),
    ]
    .map(|(second, fields)| metric_line(second, fields))
    .concat();
    let millis = bench.log("a.log", &text, profile("ms"));
    // Its values are in seconds, so the series leaves it out: listing must
    // too, although the metric can be read from it.
    bench.log("b.log", &metric_line(1, "took=9ms"), profile("s"));
    bench.chart(forty_minutes_of(vec![
        field("ratio", "ratio"),
        field("took", "took"),
    ]));
    let series = bench.read();
    assert_eq!(series.series()[1].not_applied().len(), 1);

    bench.bench().list_series_records(1, 0..2);
    bench.wait("the records", |bench| {
        bench
            .chart_records()
            .is_some_and(|records| records.stage() != &RecordsStage::Finding)
    });
    let records = some(bench.bench().chart_records());
    assert_eq!(records.stage(), &RecordsStage::Found);
    assert_eq!(records.of(), "took");
    assert_eq!(records.total(), 3);
    let sources: Vec<_> = records
        .records()
        .iter()
        .map(|record| record.provenance().source())
        .collect();
    assert_eq!(sources, [millis; 3]);
    let line = metric_line(0, "took=1ms").len() as u64;
    let starts: Vec<_> = records
        .records()
        .iter()
        .map(|record| record.span().start().get())
        .collect();
    assert_eq!(starts, [0, line, 2 * line]);
}

#[test]
fn nothing_is_listed_for_a_series_that_is_not_there() {
    let mut bench = Bench::new();
    bench.log("a.log", &metric_line(0, "took=1ms"), profile("ms"));
    bench.chart(forty_minutes_of(vec![field("took", "took")]));
    bench.bench().list_series_records(1, 0..1);
    assert!(bench.bench().chart_records().is_none());
}
