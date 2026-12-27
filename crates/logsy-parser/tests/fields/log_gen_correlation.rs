//! Correlation IDs across `log-gen` files: a value from one file is found
//! exactly where it occurs.

use log_gen::{GeneratorConfig, write_file};
use logsy_model::CancellationToken;
use logsy_parser::{FieldSourceOutcome, FieldValue};

use crate::support::{TempPath, fixture_profile, literal, must, search};

#[test]
fn a_correlation_id_is_found_exactly_where_it_occurs_across_files() {
    let profile = fixture_profile("log-gen-text.toml");
    let paths: Vec<_> = (1..=2)
        .map(|seed| {
            let path = TempPath::new("log-gen");
            let config = GeneratorConfig {
                seed,
                target_bytes: 32 * 1024,
                malformed_per_mille: 0,
                ..GeneratorConfig::default()
            };
            must(write_file(&config, path.path()), "generate");
            path
        })
        .collect();
    let first = must(std::fs::read_to_string(paths[0].path()), "read");
    let id_start = first.find("CorrelationId=").expect("an id") + "CorrelationId=".len();
    let id = &first[id_start..id_start + 16];
    let occurrences: usize = paths
        .iter()
        .map(|path| {
            must(std::fs::read_to_string(path.path()), "read")
                .matches(id)
                .count()
        })
        .sum();

    let (hits, reports) = search(
        &[(paths[0].path(), &profile), (paths[1].path(), &profile)],
        "correlation_id",
        &literal(id),
        &CancellationToken::new(),
    );

    assert_eq!(hits.len(), occurrences);
    assert!(
        hits.iter()
            .all(|hit| hit.value == FieldValue::Text(id.to_owned()))
    );
    assert_eq!(hits[0].value_span.start().get(), id_start as u64);
    for report in reports {
        match must(report.result, "result") {
            FieldSourceOutcome::Searched(counts) => {
                assert_eq!(counts.missing, 0, "every log-gen record has an id");
                assert_eq!(counts.invalid, 0);
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}
