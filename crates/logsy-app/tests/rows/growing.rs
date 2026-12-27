use crate::support::{FIRST, Viewer, lines, must};

use logsy_app::RowView;
use logsy_model::FileGeneration;

#[test]
fn the_last_line_is_read_again_when_it_grew() {
    let mut viewer = Viewer::indexed(b"one\ntw");
    viewer.settle();
    assert_eq!(viewer.shown(), ["1 one", "2 tw"]);
    viewer.append(b"o\nthree\n");
    viewer.index_all();
    viewer.settle();
    assert_eq!(viewer.shown(), ["1 one", "2 two", "3 three"]);
}

#[test]
fn a_line_that_was_complete_gets_its_successors() {
    let mut viewer = Viewer::indexed(b"one\n");
    viewer.settle();
    viewer.append(b"two\n");
    viewer.index_all();
    assert_eq!(
        viewer.shown(),
        [
            "1 one", "...", "...", "...", "...", "...", "...", "...", "...", "..."
        ]
    );
    viewer.settle();
    assert_eq!(viewer.shown(), ["1 one", "2 two"]);
}

#[test]
fn the_end_of_a_growing_source_is_its_newest_line() {
    let mut viewer = Viewer::indexed(&lines(100));
    viewer.view.to_end();
    viewer.settle();
    viewer.append(b"line 101\nline 102\n");
    viewer.index_all();
    viewer.settle();
    assert_eq!(viewer.shown()[9], "100 line 100", "nothing moves by itself");
    viewer.view.to_end();
    viewer.settle();
    assert_eq!(viewer.shown()[9], "102 line 102");
}

#[test]
fn another_generation_drops_every_row() {
    let mut viewer = Viewer::indexed(&lines(100));
    viewer.view.to_end();
    viewer.settle();
    let Some(request) = ({
        viewer.view.to_start();
        viewer.view.next_request()
    }) else {
        panic!("a jump needs rows");
    };
    let old = must(viewer.run(&request));

    let next = FileGeneration::from_raw(FIRST.get() + 1);
    let encoding = viewer.encoding;
    viewer.view.reset(next, encoding, 50);
    assert_eq!(viewer.view.generation(), next);
    assert_eq!(viewer.view.kept(), (0, 0));
    assert_eq!(viewer.view.top().offset.get(), 0);
    for answer in old {
        assert!(!viewer.view.accept(answer), "rows of another file");
    }
    assert_eq!(viewer.view.kept(), (0, 0));
    assert_eq!(viewer.shown(), ["..."; 10]);
}

#[test]
fn a_request_for_another_generation_is_refused_by_the_task() {
    let viewer = Viewer::indexed(&lines(10));
    let next = FileGeneration::from_raw(7);
    let mut view = RowView::new(next, viewer.encoding, 50, Default::default());
    view.resize(10);
    let Some(request) = view.next_request() else {
        panic!("a new view needs rows");
    };
    assert!(viewer.run(&request).is_err());
}
