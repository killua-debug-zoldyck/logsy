use logsy_analytics::{ChartPart, DistributionLimits, FrozenSources, count_events, top_values};
use logsy_model::CancellationToken;
use logsy_parser::{Query, SearchConfig, Severity};
use logsy_search::{LiteralPattern, Matcher};

use crate::support::{Log, buckets, inputs, must, profile, records, varied};

fn query(text: &str) -> Query {
    Query::from(must(Matcher::literal(&LiteralPattern {
        text: text.to_owned(),
        ..LiteralPattern::default()
    })))
}

#[test]
fn every_number_of_a_frequency_chart_leads_to_exactly_its_events() {
    let (a, b) = (Log::new(&varied(6)), Log::new(&varied(7)));
    let profile = profile();
    let logs = [&a, &b];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    let buckets = buckets(1_005, 1_150, 25);
    let queries = [query("user=u1"), query("at somewhere")];
    let (chart, _) = count_events(
        &basis.inputs(&live),
        buckets,
        &queries,
        &SearchConfig::default(),
        &CancellationToken::new(),
        |_| {},
    );
    for (index, bucket) in chart.buckets().iter().enumerate() {
        let time = must(buckets.time_range(index..index + 1).ok_or("a bucket"));
        let part = |severity, query| ChartPart::Events {
            time,
            severity,
            query,
        };
        assert!(bucket.total() > 0);
        records(&basis, &live, &part(None, None), bucket.total());
        for level in [Severity::Info, Severity::Error, Severity::Debug] {
            let expected = bucket.severities().count(level);
            records(&basis, &live, &part(Some(Some(level)), None), expected);
        }
        let unknown = bucket.severities().unknown();
        assert!(unknown > 0);
        records(&basis, &live, &part(Some(None), None), unknown);
        for (query, expected) in queries.iter().zip(bucket.query_counts()) {
            records(&basis, &live, &part(None, Some(query)), *expected);
        }
    }
}

#[test]
fn every_top_value_leads_to_exactly_its_events() {
    let (a, b) = (Log::new(&varied(8)), Log::new(&varied(9)));
    let profile = profile();
    let logs = [&a, &b];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    let sources: Vec<_> = basis.inputs(&live).iter().map(|one| one.source).collect();
    for (field, shown) in [("user", 6), ("took", 40)] {
        let (chart, _) = top_values(
            &sources,
            field,
            shown,
            &DistributionLimits::default(),
            &SearchConfig::default(),
            &CancellationToken::new(),
        );
        assert!(chart.entries().len() >= 6);
        for entry in chart.entries() {
            let part = ChartPart::TopValue {
                field,
                value: &entry.value,
            };
            let found = records(&basis, &live, &part, entry.count);
            assert_eq!(found.records[0], entry.first);
        }
    }
}
