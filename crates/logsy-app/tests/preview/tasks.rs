//! A preview beside the source it reads: replaced, closed and changed.

use logsy_app::{PreviewFrom, PreviewStage};

use crate::support::{Bench, must, some};
use crate::viewing::{PROFILE, preview, report, seconds, wait, with_profile};

#[test]
fn a_second_preview_replaces_the_first() {
    let mut bench = Bench::new();
    let a = bench.log("a.log", "10 INFO a\n", Default::default());
    let b = bench.log("b.log", "20 INFO b\n", Default::default());
    let choice = with_profile(PROFILE);
    bench.bench().preview(a, &choice, PreviewFrom::Start);
    bench.bench().preview(b, &choice, PreviewFrom::Start);
    wait(&mut bench);
    bench.frames_for_a_while();
    assert_eq!(some(bench.bench().preview_state()).source, b);
    assert_eq!(seconds(&report(&mut bench)), [Some(20)]);
}

#[test]
fn closing_it_keeps_nothing() {
    let mut bench = Bench::new();
    let source = bench.log("a.log", "10 INFO a\n", Default::default());
    bench
        .bench()
        .preview(source, &with_profile(PROFILE), PreviewFrom::Start);
    bench.bench().close_preview();
    bench.frames_for_a_while();
    assert!(bench.bench().preview_state().is_none());
}

#[test]
fn closing_the_source_drops_it() {
    let mut bench = Bench::new();
    let source = bench.log("a.log", "10 INFO a\n", Default::default());
    preview(
        &mut bench,
        source,
        &with_profile(PROFILE),
        PreviewFrom::Start,
    );
    let tab = bench.bench().session().tabs()[0].id();
    bench.bench().session_mut().close(tab);
    bench.frame();
    assert!(bench.bench().preview_state().is_none());
}

#[test]
fn a_rotated_source_makes_the_preview_stale() {
    let mut bench = Bench::new();
    let source = bench.log("a.log", "10 INFO a\n", Default::default());
    preview(
        &mut bench,
        source,
        &with_profile(PROFILE),
        PreviewFrom::Start,
    );
    assert!(!bench.bench().is_preview_stale());
    bench.append("a.log", "20 INFO b\n");
    bench.frames_for_a_while();
    assert!(!bench.bench().is_preview_stale(), "it only grew");
    must(std::fs::rename(
        bench.folder.join("a.log"),
        bench.folder.join("a.old"),
    ));
    bench.write("a.log", "30 INFO c\n");
    bench.wait("the preview to be stale", |bench| bench.is_preview_stale());
    let stage = some(bench.bench().preview_state()).stage.clone();
    assert!(matches!(stage, PreviewStage::Ready(_)));
}
