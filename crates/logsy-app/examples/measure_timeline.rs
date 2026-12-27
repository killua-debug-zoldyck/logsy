//! Measures building the unified timeline as the window does it,
//! without a window. A manual tool: neither `cargo test` nor CI runs it. It
//! only reads the files.
//!
//! ```text
//! cargo run --release -p logsy-app --example measure_timeline -- <seconds> <file>...
//! ```
//!
//! Every file is read with the generic text profile, its times taken as UTC.
//! It builds the timeline twice, the second time in place of the first, and
//! then stays for so many seconds, so that the peak memory of the process can
//! be read from outside.

use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use logsy_app::{
    ReadingChoice, SourceStage, TimelineStage, UpdateSignal, Workbench, WorkbenchConfig,
};
use logsy_parser::BuiltinProfile;

const FRAME: Duration = Duration::from_micros(6_060);
/// Rows of the list whose text is read.
const ROWS: usize = 30;

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [stays, files @ ..] = arguments.as_slice() else {
        return Err("usage: measure_timeline <seconds> <file>...".into());
    };
    let stays = Duration::from_secs(stays.parse()?);
    let signal = Arc::new(UpdateSignal::new(|| {}));
    let mut workbench = Workbench::start(WorkbenchConfig::default(), signal)?;
    for file in files {
        workbench.session_mut().open(Path::new(file))?;
    }
    wait(&mut workbench, "the files", |workbench| {
        let sources = workbench.session().sources();
        sources
            .iter()
            .all(|source| !matches!(source.stage(), SourceStage::Opening))
    })?;
    let mut choice = ReadingChoice {
        time_zone: Some("UTC".to_owned()),
        ..ReadingChoice::default()
    };
    choice.set_builtin(Some(BuiltinProfile::GenericText));
    let sources: Vec<_> = workbench
        .session()
        .sources()
        .iter()
        .map(|s| s.id())
        .collect();
    for source in sources {
        workbench.set_reading(source, choice.clone())?;
    }

    workbench.open_timeline()?;
    for build in ["first build", "second build"] {
        let started = Instant::now();
        wait(&mut workbench, build, is_ended)?;
        let timeline = workbench.timeline().ok_or("there is no timeline")?;
        let built = timeline.timeline().ok_or("it was not built")?;
        let counts = built.counts();
        println!(
            "{build}: {} entries of {} events after {:.2?}",
            built.len(),
            counts.events,
            started.elapsed()
        );
        workbench.read_timeline(0..ROWS);
        wait(&mut workbench, "the texts", |workbench| {
            workbench
                .timeline()
                .is_some_and(|timeline| !timeline.is_reading_texts())
        })?;
        if build == "first build" {
            workbench.build_timeline_now();
        }
    }
    println!("built; staying {stays:?}");
    std::thread::sleep(stays);
    workbench.shutdown();
    Ok(())
}

fn is_ended(workbench: &Workbench) -> bool {
    workbench.timeline().is_some_and(|timeline| {
        !matches!(
            timeline.stage(),
            TimelineStage::Waiting | TimelineStage::Building
        )
    })
}

/// Polls as the window does until `done`.
fn wait(
    workbench: &mut Workbench,
    what: &str,
    done: impl Fn(&Workbench) -> bool,
) -> Result<(), Box<dyn Error>> {
    let started = Instant::now();
    loop {
        workbench.poll();
        if let Some(view) = workbench.view() {
            view.rows.resize(40);
        }
        workbench.read_ahead();
        if done(workbench) {
            return Ok(());
        }
        if started.elapsed() > Duration::from_secs(600) {
            return Err(format!("never: {what}").into());
        }
        std::thread::sleep(FRAME);
    }
}
