//! Helpers of the Metrics chart: a profile with numeric fields, metrics of
//! both kinds, and waiting for the series.

use logsy_analytics::{MetricSourceSpec, MetricSpec};
use logsy_app::{ActiveMetrics, MetricsStage, MetricsTab, ReadingChoice, TabId};

use crate::support::{Bench, forty_minutes, must, some};

/// A profile for `2026-03-01 09:15:00.000 INFO took=12ms ratio=0.5` lines
/// in UTC, with an integer field `took` in ms and a float field `ratio`.
pub fn timed_profile() -> ReadingChoice {
    profile("ms")
}

/// The same profile with `took` in `unit`.
pub fn profile(unit: &str) -> ReadingChoice {
    ReadingChoice {
        profile: Some(format!(
            "schema_version = 1\nname = \"timed\"\n\
             [timestamp]\npattern = '^(?<timestamp>\\d{{4}}-\\d{{2}}-\\d{{2}} \\d{{2}}:\\d{{2}}:\\d{{2}}\\.\\d{{3}})'\n\
             format = \"%Y-%m-%d %H:%M:%S.%f\"\ntimezone = \"UTC\"\n\
             [[fields]]\nname = \"took\"\npattern = 'took=(?<took>\\S+?)ms'\ntype = \"integer\"\nunit = \"{unit}\"\n\
             [[fields]]\nname = \"ratio\"\npattern = 'ratio=(?<ratio>\\S+)'\ntype = \"float\"\n\
             [multiline]\nstrategy = \"timestamp_boundary\"\n"
        )),
        time_zone: None,
        reference_year: None,
    }
}

/// A metric from the profile field `field`.
pub fn field(name: &str, field: &str) -> MetricSpec {
    MetricSpec {
        name: name.to_owned(),
        source: MetricSourceSpec::Field {
            name: field.to_owned(),
        },
        value_type: None,
        unit: None,
    }
}

/// A metric from the named capture `group` of `pattern`.
pub fn capture(name: &str, pattern: &str, group: &str, value_type: &str) -> MetricSpec {
    MetricSpec {
        name: name.to_owned(),
        source: MetricSourceSpec::Capture {
            pattern: pattern.to_owned(),
            group: group.to_owned(),
        },
        value_type: Some(value_type.to_owned()),
        unit: None,
    }
}

/// `series` over the 40 minutes from 09:15:00: 240 buckets of 10 s.
pub fn forty_minutes_of(series: Vec<MetricSpec>) -> MetricsTab {
    MetricsTab {
        sources: None,
        series,
        range: Some(forty_minutes()),
    }
}

pub trait MetricsBench {
    /// Opens the Metrics tab, charts `choice` and waits for it.
    fn chart(&mut self, choice: MetricsTab) -> TabId;
    fn wait_for_metrics(&mut self);
    fn metrics(&mut self) -> &ActiveMetrics;
    /// The chart, which must be read.
    fn read(&mut self) -> &ActiveMetrics;
}

impl MetricsBench for Bench {
    fn chart(&mut self, choice: MetricsTab) -> TabId {
        let tab = must(self.bench().open_metrics());
        self.bench().set_metrics_choice(choice);
        self.wait_for_metrics();
        tab
    }

    fn wait_for_metrics(&mut self) {
        self.wait("the series", |bench| {
            bench.metrics().is_some_and(|metrics| {
                !matches!(
                    metrics.stage(),
                    MetricsStage::Waiting | MetricsStage::Reading
                )
            })
        });
    }

    fn metrics(&mut self) -> &ActiveMetrics {
        some(self.bench().metrics())
    }

    fn read(&mut self) -> &ActiveMetrics {
        let metrics = self.metrics();
        assert_eq!(metrics.stage(), &MetricsStage::Read);
        metrics
    }
}

/// A line of the profile's format, `seconds` after 09:15:00.
pub fn metric_line(seconds: u32, fields: &str) -> String {
    crate::support::text_line(seconds, "INFO", fields)
}
