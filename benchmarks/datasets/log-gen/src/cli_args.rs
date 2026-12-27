use std::path::PathBuf;

use log_gen::{Encoding, GeneratorConfig, LineEnding, ScenarioKind};

pub(crate) const USAGE: &str = "\
usage: log-gen file <output-file> [options]
       log-gen rotation <output-dir> [--rotated-files N] [options]
       log-gen truncation <output-dir> [options]
       log-gen replacement <output-dir> [options]

options (defaults in brackets):
  --seed N                      pseudo-random seed [0]
  --size N[K|M|G]               target size in bytes; K/M/G are 1024-based [1M]
  --encoding NAME               utf8 | utf8-bom | utf16le | utf16be [utf8]
  --line-ending NAME            lf | crlf | mixed [lf]
  --start-unix-ms N             first timestamp, UTC Unix ms [1767225600000]
  --interval-ms N               time between records [100]
  --multiline-per-mille N       ERROR records with stack traces [20]
  --long-line-per-mille N       records padded to --long-line-bytes [1]
  --long-line-bytes N[K|M|G]    minimum long-line length [64K]
  --malformed-per-mille N       malformed records [5]
  --out-of-order-per-mille N    records moved back in time [0]
  --out-of-order-max-ms N       largest backward shift [5000]
  --partial-final-record        omit the last line terminator

Output paths must not exist; nothing is overwritten.";

/// What the command line asks for.
pub(crate) enum Command {
    File {
        path: PathBuf,
        config: GeneratorConfig,
    },
    Scenario {
        kind: ScenarioKind,
        dir: PathBuf,
        config: GeneratorConfig,
    },
}

/// Parses arguments after the program name. Errors are messages for the
/// user, printed with [`USAGE`].
pub(crate) fn parse(mut args: impl Iterator<Item = String>) -> Result<Command, String> {
    let command = args.next().ok_or("missing command")?;
    let target = PathBuf::from(args.next().ok_or("missing output path")?);
    let mut config = GeneratorConfig::default();
    let mut rotated_files: Option<u32> = None;

    while let Some(option) = args.next() {
        if option == "--partial-final-record" {
            config.partial_final_record = true;
            continue;
        }
        let value = args
            .next()
            .ok_or_else(|| format!("{option} needs a value"))?;
        let invalid = || format!("invalid value for {option}: {value}");
        match option.as_str() {
            "--seed" => config.seed = value.parse().map_err(|_| invalid())?,
            "--size" => config.target_bytes = parse_size(&value).ok_or_else(invalid)?,
            "--encoding" => config.encoding = parse_encoding(&value).ok_or_else(invalid)?,
            "--line-ending" => {
                config.line_ending = parse_line_ending(&value).ok_or_else(invalid)?;
            }
            "--start-unix-ms" => config.start_unix_ms = value.parse().map_err(|_| invalid())?,
            "--interval-ms" => config.interval_ms = value.parse().map_err(|_| invalid())?,
            "--multiline-per-mille" => {
                config.multiline_per_mille = value.parse().map_err(|_| invalid())?;
            }
            "--long-line-per-mille" => {
                config.long_line_per_mille = value.parse().map_err(|_| invalid())?;
            }
            "--long-line-bytes" => {
                config.long_line_bytes = parse_size(&value)
                    .and_then(|bytes| u32::try_from(bytes).ok())
                    .ok_or_else(invalid)?;
            }
            "--malformed-per-mille" => {
                config.malformed_per_mille = value.parse().map_err(|_| invalid())?;
            }
            "--out-of-order-per-mille" => {
                config.out_of_order_per_mille = value.parse().map_err(|_| invalid())?;
            }
            "--out-of-order-max-ms" => {
                config.out_of_order_max_ms = value.parse().map_err(|_| invalid())?;
            }
            "--rotated-files" if command == "rotation" => {
                rotated_files = Some(value.parse().map_err(|_| invalid())?);
            }
            _ => return Err(format!("unknown option {option} for {command}")),
        }
    }

    match command.as_str() {
        "file" => Ok(Command::File {
            path: target,
            config,
        }),
        "rotation" => Ok(Command::Scenario {
            kind: ScenarioKind::Rotation {
                rotated_files: rotated_files.unwrap_or(1),
            },
            dir: target,
            config,
        }),
        "truncation" => Ok(Command::Scenario {
            kind: ScenarioKind::Truncation,
            dir: target,
            config,
        }),
        "replacement" => Ok(Command::Scenario {
            kind: ScenarioKind::Replacement,
            dir: target,
            config,
        }),
        _ => Err(format!("unknown command {command}")),
    }
}

/// Bytes with an optional 1024-based `K`, `M` or `G` suffix.
fn parse_size(text: &str) -> Option<u64> {
    let (digits, multiplier) = match text.char_indices().last() {
        Some((index, 'K' | 'k')) => (&text[..index], 1u64 << 10),
        Some((index, 'M' | 'm')) => (&text[..index], 1u64 << 20),
        Some((index, 'G' | 'g')) => (&text[..index], 1u64 << 30),
        _ => (text, 1),
    };
    digits.parse::<u64>().ok()?.checked_mul(multiplier)
}

fn parse_encoding(text: &str) -> Option<Encoding> {
    match text {
        "utf8" => Some(Encoding::Utf8),
        "utf8-bom" => Some(Encoding::Utf8Bom),
        "utf16le" => Some(Encoding::Utf16Le),
        "utf16be" => Some(Encoding::Utf16Be),
        _ => None,
    }
}

fn parse_line_ending(text: &str) -> Option<LineEnding> {
    match text {
        "lf" => Some(LineEnding::Lf),
        "crlf" => Some(LineEnding::CrLf),
        "mixed" => Some(LineEnding::Mixed),
        _ => None,
    }
}
