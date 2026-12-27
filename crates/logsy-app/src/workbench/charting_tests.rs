//! What needs a source that fails while its metrics are read, which the
//! public interface cannot bring about.

use std::cell::Cell;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use logsy_analytics::{AggregationLimits, MetricSourceSpec, MetricSpec};
use logsy_model::{CancellationToken, SourceId};
use logsy_parser::{ProfileLimits, TimeRange, UtcTimestamp};

use crate::metrics::{MetricsAnswer, MetricsRequest, read};
use crate::{ReadingChoice, UpdateSignal, Workbench, WorkbenchConfig};

/// A hit means that something never happens, not that the machine is slow.
const DEADLINE: Duration = Duration::from_secs(60);

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

fn some<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("there is none"))
}

/// A line `second` seconds after 09:15:00, within the hour, with a value.
fn line(second: u32) -> String {
    format!(
        "2026-03-01 09:{:02}:{:02}.000 INFO took={}ms\n",
        15 + second / 60 % 45,
        second % 60,
        second % 10
    )
}

fn timed_profile() -> ReadingChoice {
    ReadingChoice {
        profile: Some(
            "schema_version = 1\nname = \"timed\"\n\
             [timestamp]\npattern = '^(?<timestamp>\\d{4}-\\d{2}-\\d{2} \\d{2}:\\d{2}:\\d{2}\\.\\d{3})'\n\
             format = \"%Y-%m-%d %H:%M:%S.%f\"\ntimezone = \"UTC\"\n\
             [[fields]]\nname = \"took\"\npattern = 'took=(?<took>\\d+)ms'\ntype = \"integer\"\n"
                .to_owned(),
        ),
        ..ReadingChoice::default()
    }
}

fn took(name: &str) -> MetricSpec {
    MetricSpec {
        name: name.to_owned(),
        source: MetricSourceSpec::Field {
            name: "took".to_owned(),
        },
        value_type: None,
        unit: None,
    }
}

/// `broken.log` of 3,000 values and `good.log` of one, both open.
struct Logs {
    folder: PathBuf,
    workbench: Workbench,
    broken: SourceId,
    good: SourceId,
}

impl Logs {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "logsy-app-charting-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir_all(&folder));
        must(fs::write(
            folder.join("broken.log"),
            (0..3_000).map(line).collect::<String>(),
        ));
        must(fs::write(folder.join("good.log"), line(31)));
        let signal = Arc::new(UpdateSignal::new(|| {}));
        let mut workbench = must(Workbench::start(WorkbenchConfig::default(), signal));
        must(workbench.session_mut().open(&folder.join("broken.log")));
        must(workbench.session_mut().open(&folder.join("good.log")));
        let started = Instant::now();
        while !workbench
            .session()
            .sources()
            .iter()
            .all(|source| source.file().is_some())
        {
            workbench.poll();
            assert!(started.elapsed() < DEADLINE, "never: the files");
            std::thread::sleep(Duration::from_millis(1));
        }
        let ids: Vec<_> = workbench
            .session()
            .sources()
            .iter()
            .map(|one| one.id())
            .collect();
        for id in &ids {
            must(workbench.set_reading(*id, timed_profile()));
        }
        Self {
            folder,
            workbench,
            broken: ids[0],
            good: ids[1],
        }
    }

    /// Reads two metrics, cutting `broken.log` short once the task first
    /// tells progress beyond `after` bytes; with their distributions if
    /// `distributions`.
    fn read_cut(&self, range: Option<TimeRange>, distributions: bool, after: u64) -> MetricsAnswer {
        let request = MetricsRequest {
            sources: self.workbench.sources_to_read(),
            chosen: None,
            series: vec![took("first"), took("second")],
            range,
            search: self.workbench.config.timeline.search,
            profiles: ProfileLimits::default(),
            regex: self.workbench.config.search.regex,
            buckets: AggregationLimits::default(),
            distributions,
        };
        let cut = Cell::new(false);
        let path = self.folder.join("broken.log");
        let answer = read(request, &CancellationToken::new(), |progress| {
            if progress.completed > after && !cut.replace(true) {
                must(fs::write(&path, line(0)));
            }
        });
        assert!(cut.get(), "never cut");
        answer
    }

    /// The bytes of both logs.
    fn len(&self) -> u64 {
        ["broken.log", "good.log"]
            .iter()
            .map(|name| must(fs::metadata(self.folder.join(name))).len())
            .sum()
    }

    fn end(self) {
        self.workbench.shutdown();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn forty_minutes() -> TimeRange {
    let at = |seconds: i64| some(UtcTimestamp::from_unix(1_772_356_500 + seconds, 0));
    must(TimeRange::new(at(0), at(2_400)))
}

#[test]
fn a_source_that_fails_while_read_is_listed_and_adds_to_no_series() {
    for range in [Some(forty_minutes()), None] {
        let logs = Logs::new();
        let Ok(Some(charted)) = logs.read_cut(range, false, 0) else {
            panic!("not read");
        };
        let [failed] = charted.failed.as_slice() else {
            panic!("{:?}", charted.failed);
        };
        assert_eq!(failed.source, logs.broken);
        assert_eq!(failed.label, "broken.log");
        assert!(!failed.reason.is_empty());
        // Read again without it, and not read for the second metric: only
        // the good source's one value is in either.
        for series in &charted.series {
            assert_eq!(series.summary().total_count(), 1, "{}", series.name());
            assert!(series.not_applied().is_empty());
        }
        let read: Vec<_> = charted.read.iter().map(|one| one.source).collect();
        assert_eq!(read, [logs.good]);
        logs.end();
    }
}

#[test]
fn a_source_that_fails_while_a_distribution_is_read_leaves_that_series_without_one() {
    let logs = Logs::new();
    // Once the first metric's values were read, while its distribution is.
    let Ok(Some(charted)) = logs.read_cut(Some(forty_minutes()), true, logs.len()) else {
        panic!("not read");
    };
    let first = some(charted.series[0].distribution());
    let why = first.as_ref().err().map(String::as_str).unwrap_or_default();
    assert!(
        why.starts_with("a source could not be read again: "),
        "{why}"
    );
    // The series itself keeps the values of its first reading, before the
    // cut.
    assert!(charted.series[0].summary().total_count() > 1);
    logs.end();
}
