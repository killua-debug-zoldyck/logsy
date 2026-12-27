use crate::support::{Log, PROFILE};

#[test]
fn totals_count_every_kind_of_error_over_the_previewed_records() {
    let log = Log::new(
        b"head\n\
          100 INFO took=1 user=a\n\
          x9 LOUD took=z\n\
          102 took=99999999999999999999\n\
          103 WARN\n",
    );
    let totals = log.preview_with(PROFILE).totals;
    assert_eq!(
        (totals.records, totals.headless, totals.truncated),
        (5, 1, 0)
    );
    let time = totals.timestamps;
    assert_eq!(
        (time.read, time.missing, time.invalid, time.unplaced),
        (3, 1, 1, 0)
    );
    let severity = totals.severities;
    assert_eq!(
        (severity.read, severity.missing, severity.unrecognized),
        (2, 2, 1)
    );
    let fields: Vec<_> = totals
        .fields
        .iter()
        .map(|one| (one.name.as_str(), one.values, one.missing, one.invalid))
        .collect();
    assert_eq!(fields, [("took", 1, 2, 2), ("user", 1, 4, 0)]);
}

#[test]
fn a_time_that_cannot_be_placed_is_its_own_kind() {
    let profile = "schema_version = 1\nname = \"no year\"\n[timestamp]\n\
                   pattern = '^(?<timestamp>\\S+ \\S+)'\nformat = \"%m-%d %H:%M\"\n\
                   timezone = \"UTC\"\n";
    let log = Log::new(b"03-01 09:15 a\n");
    let times = log.preview_with(profile).totals.timestamps;
    assert_eq!((times.unplaced, times.invalid, times.read), (1, 0, 0));
}
