//! Measures counting the events of the Events chart as the window does it
//!, without a window. A manual tool: neither `cargo test` nor CI runs
//! it. It only reads the files.
//!
//! ```text
//! cargo run --release -p logsy-app --example measure_frequency -- <seconds> <query> <file>...
//! ```
//!
//! Every file is read with the generic text profile, its times taken as UTC.
//! It counts the whole time (two passes: the times, then the counts) with
//! `query`, then again in place of the first, and stays for so many seconds,
//! so that the peak memory of the process can be read from outside.

use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use logsy_app::{
    FrequencyChoice, FrequencyStage, ReadingChoice, SearchInput, SourceStage, UpdateSignal,
    Workbench, WorkbenchConfig,
};
use logsy_parser::BuiltinProfile;

const FRAME: Duration = Duration::from_micros(6_060);

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [stays, query, files @ ..] = arguments.as_slice() else {
        return Err("usage: measure_frequency <seconds> <query> <file>...".into());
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

    workbench.show_frequency();
    workbench.set_frequency_choice(FrequencyChoice {
        query: Some(SearchInput {
            text: query.clone(),
            ..SearchInput::default()
        }),
        ..FrequencyChoice::default()
    });
    for count in ["first count", "second count"] {
        let started = Instant::now();
        wait(&mut workbench, count, is_ended)?;
        let active = workbench.frequency().ok_or("there is no chart")?;
        if active.stage() != &FrequencyStage::Counted {
            return Err(format!("{count}: {:?}", active.stage()).into());
        }
        let buckets = active.window().total();
        let values = active.values(0..buckets).ok_or("there are no counts")?;
        println!(
            "{count}: {} events in {buckets} buckets, {} match, {} bytes read, after {:.2?}",
            values.total,
            values.query.unwrap_or(0),
            active.progress().completed,
            started.elapsed()
        );
        if count == "first count" {
            workbench.count_now();
        }
    }
    println!("counted; staying {stays:?}");
    std::thread::sleep(stays);
    workbench.shutdown();
    Ok(())
}

fn is_ended(workbench: &Workbench) -> bool {
    workbench.frequency().is_some_and(|active| {
        !matches!(
            active.stage(),
            FrequencyStage::Waiting | FrequencyStage::Counting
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
