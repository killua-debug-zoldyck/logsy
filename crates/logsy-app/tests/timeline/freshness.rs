//! A timeline is a picture of one moment: what changed since is said.

use logsy_app::Freshness;
use logsy_model::SourceId;

use crate::support::{Bench, some, text_in_utc, text_line};

fn built() -> (Bench, SourceId, SourceId) {
    let mut bench = Bench::new();
    let a = [0, 2].map(|at| text_line(at, "INFO", "a")).concat();
    let a = bench.log("a.log", &a, text_in_utc());
    let b = bench.log("b.log", &text_line(1, "INFO", "b"), text_in_utc());
    bench.build();
    for source in [a, b] {
        assert_eq!(bench.active().freshness(source), Freshness::Unchanged);
    }
    (bench, a, b)
}

fn wait_for(bench: &mut Bench, source: SourceId, freshness: Freshness) {
    bench.wait("the change", |bench| {
        some(bench.timeline()).freshness(source) == freshness
    });
}

#[test]
fn a_grown_source_is_reported_and_building_again_includes_it() {
    let (mut bench, a, b) = built();
    bench.append("a.log", &text_line(3, "INFO", "more"));
    wait_for(&mut bench, a, Freshness::Grown);
    assert_eq!(bench.active().freshness(b), Freshness::Unchanged);
    assert_eq!(bench.timeline().len(), 3, "it does not follow");
    bench.bench().build_timeline_now();
    bench.wait_for_end();
    assert_eq!(bench.timeline().len(), 4);
    assert_eq!(bench.active().freshness(a), Freshness::Unchanged);
}

#[test]
fn a_truncated_source_is_stale() {
    let (mut bench, a, _) = built();
    bench.write("a.log", "x\n");
    wait_for(&mut bench, a, Freshness::Replaced);
}

#[test]
fn a_closed_source_is_said_to_be_closed() {
    let (mut bench, a, _) = built();
    let tab = bench.bench().session().tabs()[0].id();
    bench.bench().session_mut().close(tab);
    wait_for(&mut bench, a, Freshness::Closed);
}
