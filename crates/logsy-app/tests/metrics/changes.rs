//! The series say how their sources changed since they were read, and keep
//! their values.

use logsy_app::Freshness;

use crate::metric_support::{MetricsBench, field, forty_minutes_of, metric_line, timed_profile};
use crate::support::Bench;

#[test]
fn a_grown_replaced_or_closed_source_is_said_and_the_values_stay() {
    let mut bench = Bench::new();
    let a = bench.log("a.log", &metric_line(1, "took=4ms"), timed_profile());
    let b = bench.log("b.log", &metric_line(2, "took=5ms"), timed_profile());
    bench.chart(forty_minutes_of(vec![field("took", "took")]));
    bench.append("a.log", &metric_line(3, "took=6ms"));
    bench.wait("a.log grown", |bench| {
        bench
            .metrics()
            .is_some_and(|metrics| metrics.freshness(a) == Freshness::Grown)
    });
    assert_eq!(bench.read().series()[0].summary().total_count(), 2);
    let tab = bench.bench().session().tabs()[1].id();
    bench.bench().session_mut().close(tab);
    bench.wait("b.log closed", |bench| {
        bench
            .metrics()
            .is_some_and(|metrics| metrics.freshness(b) == Freshness::Closed)
    });
    // Shorter: truncated, then written again.
    bench.write("a.log", &metric_line(9, "took=1ms"));
    bench.wait("a.log replaced", |bench| {
        bench
            .metrics()
            .is_some_and(|metrics| metrics.freshness(a) == Freshness::Replaced)
    });
    assert_eq!(bench.read().series()[0].summary().total_count(), 2);
}
