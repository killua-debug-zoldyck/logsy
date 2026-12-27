//! Measures a search in one file as the window runs it, without a
//! window. A manual tool: neither `cargo test` nor CI runs it. It only reads
//! the file.
//!
//! ```text
//! cargo run --release -p logsy-app --example measure_search -- <file> <text|regex|anycase> <pattern>
//! ```
//!
//! It opens the file, waits until every line is indexed, and searches. Between
//! two frames of a 165 Hz display it does what the window does in a frame, so
//! "first match" means the first frame that could show one. "Longest frame" is
//! the time that this takes on the UI thread, without drawing.

use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use logsy_app::{SearchInput, SearchStage, UpdateSignal, Workbench, WorkbenchConfig};
use logsy_search::CaseSensitivity;

const FRAME: Duration = Duration::from_micros(6_060);
/// Rows of the log and of the list of results.
const ROWS: (usize, u64) = (40, 8);

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [file, kind, pattern] = arguments.as_slice() else {
        return Err("usage: measure_search <file> <text|regex|anycase> <pattern>".into());
    };
    let input = SearchInput {
        text: pattern.clone(),
        is_regex: kind == "regex",
        case: if kind == "anycase" {
            CaseSensitivity::Insensitive
        } else {
            CaseSensitivity::Sensitive
        },
        whole_word: false,
    };
    let signal = Arc::new(UpdateSignal::new(|| {}));
    let mut workbench = Workbench::start(WorkbenchConfig::default(), signal)?;
    workbench.session_mut().open(Path::new(file))?;

    let opened = Instant::now();
    loop {
        frame(&mut workbench);
        let indexed = workbench
            .view()
            .is_some_and(|view| view.now.indexed_bytes == view.now.source_len);
        if indexed {
            break;
        }
        std::thread::sleep(FRAME);
    }
    println!("indexed after {:.2?}", opened.elapsed());

    let started = Instant::now();
    workbench.search(input);
    let mut first = None;
    let mut longest = Duration::ZERO;
    loop {
        let began = Instant::now();
        frame(&mut workbench);
        longest = longest.max(began.elapsed());
        let search = workbench.active_search().ok_or("the search is gone")?;
        let totals = search.totals();
        if totals.found > 0 && first.is_none() {
            first = Some(started.elapsed());
        }
        match search.stage() {
            SearchStage::Running => std::thread::sleep(FRAME.saturating_sub(began.elapsed())),
            SearchStage::Failed(reason) => return Err(reason.clone().into()),
            SearchStage::Stopped => return Err("the search was stopped".into()),
            SearchStage::Complete(_) => {
                let took = started.elapsed();
                let mib = totals.total_bytes as f64 / (1024.0 * 1024.0);
                println!(
                    "{} matches, {} kept; first after {:.1?}, all after {took:.2?} ({:.0} MiB/s); \
                     longest frame {longest:.2?}",
                    totals.found,
                    totals.kept,
                    first.unwrap_or_default(),
                    mib / took.as_secs_f64()
                );
                workbench.shutdown();
                return Ok(());
            }
        }
    }
}

/// What the window does in one frame, without drawing.
fn frame(workbench: &mut Workbench) {
    workbench.poll();
    if let Some(view) = workbench.view() {
        view.rows.resize(ROWS.0);
        let window = view.rows.window();
        if let Some(search) = view.search {
            search.mark_rows(&window);
        }
    }
    workbench.read_results(0..ROWS.1);
    workbench.read_ahead();
}
