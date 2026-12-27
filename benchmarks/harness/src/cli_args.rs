use std::ffi::OsString;
use std::path::PathBuf;
use std::str::FromStr;

use logsy_bench::{
    AggregateWorkload, CacheState, ExternalCommand, GotoWorkload, IndexWorkload, MergeWorkload,
    SearchPattern, SearchWorkload,
};

pub(crate) const USAGE: &str = "\
usage: logsy-bench index <file> [--interval N] [--chunk-len N]
       logsy-bench goto <file> [--interval N] [--chunk-len N] [--lookups N]
       logsy-bench search <file> (--literal TEXT | --regex PATTERN)... [--ignore-case]
                   [--chunk-len N] [--max-line-len N] [--segment-len N] [--dfa-limit N]
                   [--keep N]
       logsy-bench aggregate [--samples N] [--buckets N] [--bins N] [--accuracy X]
       logsy-bench merge [--events N] [--sources N] [--buffer N]
       logsy-bench external [--file FILE] -- <program> [arguments...]

options of every workload:
  --runs N        how often to run it [5]
  --cache STATE   warm (file read once before each run) or cold (best effort) [warm]
  --hold          wait for a line on standard input after the report, so the
                  peak working set can be read from outside

Defaults of the other options are the product's own. Lengths are in bytes.
`external` runs a program you have already installed and measures its wall time.";

const DEFAULT_RUNS: u32 = 5;

/// What to measure.
#[derive(Debug)]
pub(crate) enum Workload {
    Index(PathBuf, IndexWorkload),
    Goto(PathBuf, GotoWorkload),
    Search(PathBuf, SearchWorkload),
    Aggregate(AggregateWorkload),
    Merge(MergeWorkload),
    External(ExternalCommand),
}

/// The whole command line.
#[derive(Debug)]
pub(crate) struct Arguments {
    pub(crate) workload: Workload,
    pub(crate) runs: u32,
    pub(crate) cache: CacheState,
    pub(crate) hold: bool,
}

/// Parses arguments after the program name. Errors are messages for the
/// user, printed with [`USAGE`].
pub(crate) fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Arguments, String> {
    let name = text(args.next().ok_or("missing workload")?)?;
    let mut workload = match name.as_str() {
        "index" => Workload::Index(file(&mut args)?, IndexWorkload::default()),
        "goto" => Workload::Goto(file(&mut args)?, GotoWorkload::default()),
        "search" => Workload::Search(file(&mut args)?, SearchWorkload::default()),
        "aggregate" => Workload::Aggregate(AggregateWorkload::default()),
        "merge" => Workload::Merge(MergeWorkload::default()),
        "external" => Workload::External(ExternalCommand {
            program: PathBuf::new(),
            args: Vec::new(),
            cached_file: None,
        }),
        _ => return Err(format!("unknown workload {name}")),
    };
    let (mut runs, mut cache, mut hold) = (DEFAULT_RUNS, CacheState::default(), false);
    while let Some(option) = args.next() {
        let option = text(option)?;
        match (option.as_str(), &mut workload) {
            ("--hold", _) => hold = true,
            ("--runs", _) => runs = number(&option, &mut args)?,
            ("--cache", _) => cache = cache_state(&option, &mut args)?,
            ("--ignore-case", Workload::Search(_, search)) => search.ignore_case = true,
            ("--", Workload::External(command)) => {
                command.program = args.next().ok_or("missing program after --")?.into();
                command.args = args.by_ref().collect();
            }
            (_, workload) => set_option(workload, &option, &mut args)?,
        }
    }
    if let Workload::External(command) = &workload
        && command.program.as_os_str().is_empty()
    {
        return Err("external needs -- and the program to run".to_owned());
    }
    Ok(Arguments {
        workload,
        runs,
        cache,
        hold,
    })
}

/// Sets an option that belongs to one workload.
fn set_option(
    workload: &mut Workload,
    option: &str,
    args: &mut impl Iterator<Item = OsString>,
) -> Result<(), String> {
    match (option, workload) {
        ("--interval", Workload::Index(_, index)) => index.interval = number(option, args)?,
        ("--chunk-len", Workload::Index(_, index)) => index.chunk_len = number(option, args)?,
        ("--interval", Workload::Goto(_, goto)) => goto.interval = number(option, args)?,
        ("--chunk-len", Workload::Goto(_, goto)) => goto.chunk_len = number(option, args)?,
        ("--lookups", Workload::Goto(_, goto)) => goto.lookups = number(option, args)?,
        ("--literal", Workload::Search(_, search)) => {
            let pattern = SearchPattern::Literal(text(value(option, args)?)?);
            search.patterns.push(pattern);
        }
        ("--regex", Workload::Search(_, search)) => {
            let pattern = SearchPattern::Regex(text(value(option, args)?)?);
            search.patterns.push(pattern);
        }
        ("--chunk-len", Workload::Search(_, search)) => search.chunk_len = number(option, args)?,
        ("--max-line-len", Workload::Search(_, search)) => {
            search.max_line_len = number(option, args)?;
        }
        ("--segment-len", Workload::Search(_, search)) => {
            search.segment_len = number(option, args)?;
        }
        ("--dfa-limit", Workload::Search(_, search)) => {
            search.dfa_size_limit = number(option, args)?;
        }
        ("--keep", Workload::Search(_, search)) => search.keep = Some(number(option, args)?),
        ("--samples", Workload::Aggregate(work)) => work.samples = number(option, args)?,
        ("--buckets", Workload::Aggregate(work)) => work.buckets = number(option, args)?,
        ("--bins", Workload::Aggregate(work)) => work.bins = number(option, args)?,
        ("--accuracy", Workload::Aggregate(work)) => work.accuracy = number(option, args)?,
        ("--events", Workload::Merge(work)) => work.events = number(option, args)?,
        ("--sources", Workload::Merge(work)) => work.sources = number(option, args)?,
        ("--buffer", Workload::Merge(work)) => work.buffer = number(option, args)?,
        ("--file", Workload::External(command)) => {
            command.cached_file = Some(value(option, args)?.into());
        }
        _ => return Err(format!("unknown option {option} for this workload")),
    }
    Ok(())
}

fn file(args: &mut impl Iterator<Item = OsString>) -> Result<PathBuf, String> {
    Ok(args.next().ok_or("missing file")?.into())
}

fn value(option: &str, args: &mut impl Iterator<Item = OsString>) -> Result<OsString, String> {
    args.next().ok_or_else(|| format!("{option} needs a value"))
}

fn text(argument: OsString) -> Result<String, String> {
    argument
        .into_string()
        .map_err(|argument| format!("not valid Unicode: {}", argument.display()))
}

fn number<T: FromStr>(
    option: &str,
    args: &mut impl Iterator<Item = OsString>,
) -> Result<T, String> {
    let value = text(value(option, args)?)?;
    value
        .parse()
        .map_err(|_| format!("invalid value for {option}: {value}"))
}

fn cache_state(
    option: &str,
    args: &mut impl Iterator<Item = OsString>,
) -> Result<CacheState, String> {
    let value = text(value(option, args)?)?;
    [CacheState::Warm, CacheState::Cold]
        .into_iter()
        .find(|state| state.name() == value)
        .ok_or_else(|| format!("invalid value for {option}: {value}"))
}
