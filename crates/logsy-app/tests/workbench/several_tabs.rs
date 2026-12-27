//! One search at a time, also with several files open.

use logsy_app::Step::Next;

use crate::support::{Bench, lines, some};

#[test]
fn the_search_stays_with_its_file() {
    let mut bench = Bench::with(Default::default());
    let a = bench.open("a.log", lines(100, |line| line % 10 == 0));
    let b = bench.open("b.log", lines(100, |line| line % 20 == 0));
    bench.bench().session_mut().activate(a);
    bench.settle();
    bench.search("hit");
    let found = bench.active().source();

    bench.bench().session_mut().activate(b);
    bench.settle();
    assert!(some(bench.bench().view()).search.is_none());
    assert_eq!(bench.step(Next), Some(10), "the other file is not touched");
    assert_eq!(bench.selected(), None);

    bench.bench().session_mut().activate(a);
    bench.settle();
    assert!(some(bench.bench().view()).search.is_some());
    assert_eq!(bench.step(Next), Some(20));

    bench.bench().session_mut().activate(b);
    bench.settle();
    bench.search("hit");
    assert_ne!(bench.active().source(), found);
    assert_eq!(bench.totals().found, 5, "the new search took its place");

    bench.bench().session_mut().close(a);
    bench.settle();
    assert_eq!(bench.totals().found, 5, "another file was closed");
}
