//! What hidden tabs keep, which nothing on screen shows.

use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};

use logsy_model::ByteOffset;

use crate::{TabId, UpdateSignal, Workbench, WorkbenchConfig};

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// Draws nothing, but asks for rows as a window of 20 rows does, until `done`.
fn run(workbench: &mut Workbench, done: impl Fn(&mut Workbench) -> bool) {
    let started = Instant::now();
    while !done(workbench) {
        assert!(started.elapsed() < Duration::from_secs(10), "never done");
        workbench.poll();
        if let Some(view) = workbench.view() {
            view.rows.resize(20);
        }
        workbench.read_ahead();
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn is_shown(workbench: &mut Workbench, tab: TabId) -> bool {
    workbench.view().is_some_and(|view| {
        view.tab == tab && view.rows.kept().0 > 0 && view.now.indexed_bytes == view.now.source_len
    })
}

#[test]
fn a_hidden_tab_keeps_its_place_and_its_index_but_no_rows() {
    let folder = std::env::temp_dir().join(format!("logsy-app-switch-{}", std::process::id()));
    must(fs::create_dir(&folder));
    let paths = ["a", "b"].map(|name| folder.join(name));
    for path in &paths {
        must(fs::write(path, "line\n".repeat(50_000)));
    }
    let signal = Arc::new(UpdateSignal::new(|| {}));
    let mut workbench = must(Workbench::start(WorkbenchConfig::default(), signal));
    let a = must(workbench.session_mut().open(&paths[0]));
    run(&mut workbench, |workbench| is_shown(workbench, a));
    if let Some(mut view) = workbench.view() {
        view.rows.to_offset(ByteOffset::new(5_000));
        view.moved(false);
    }
    let top = |workbench: &Workbench| workbench.rows.get(&a).and_then(|rows| rows.top().line);
    run(&mut workbench, |workbench| top(workbench) == Some(1_001));

    let b = must(workbench.session_mut().open(&paths[1]));
    run(&mut workbench, |workbench| is_shown(workbench, b));
    assert_eq!(workbench.rows.get(&a).map(|rows| rows.kept()), Some((0, 0)));

    workbench.session_mut().activate(a);
    run(&mut workbench, |workbench| {
        let mut sources = workbench.sources.values();
        assert!(sources.all(|now| now.line_count == 50_000), "indexed again");
        is_shown(workbench, a)
    });
    assert_eq!(top(&workbench), Some(1_001));

    workbench.session_mut().close(a);
    workbench.poll();
    assert!(!workbench.rows.contains_key(&a));
    assert_eq!(workbench.sources.len(), 1);

    workbench.session_mut().close(b);
    // Windows refuses to rename a folder with an open file in it.
    let moved = folder.with_extension("moved");
    run(&mut workbench, |_| fs::rename(&folder, &moved).is_ok());
    must(fs::rename(&moved, &folder));
    workbench.shutdown();
    must(fs::remove_dir_all(&folder));
}
