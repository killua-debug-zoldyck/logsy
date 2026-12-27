//! Opt-in check of go-to, selection and copy beyond 4 GiB. Not run
//! by `cargo test` or CI.
//!
//! ```powershell
//! cargo run --release -p logsy-app --example verify_large_navigation -- D:\datasets\logsy-navigation.log
//! ```
//!
//! It creates a sparse file of a little over 5 GiB at the given path, which
//! must not exist and must be on NTFS: short lines, one line of 5 GiB of
//! zero bytes that takes no disk space, then lines with multi-byte characters.
//! It indexes the file, checks every answer against what it wrote, and
//! deletes the file, also when a check fails.

use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use logsy_app::{
    CopyLimit, CopyOutcome, IndexedSource, LineTarget, OffsetTarget, Selection, SelectionError,
    copy_selection, go_to_line, go_to_offset, select_lines,
};
use logsy_index::{CheckpointInterval, FollowedIndex, LineScanner};
use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
use logsy_model::{ByteOffset, CancellationToken, FileGeneration, SourceId};

/// Short lines before and after the giant one. One less than a multiple of
/// the default checkpoint interval, so that a checkpoint follows the giant
/// line: a line between the two costs a scan of the giant one.
const LINES: u64 = 5 * 1024 - 1;
/// Where the lines after the giant one start.
const FAR: u64 = 5 << 30;
const CHUNK: usize = 1024 * 1024;

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_file(&self.0) {
            eprintln!("delete {} yourself: {error}", self.0.display());
        }
    }
}

fn line(number: u64) -> String {
    format!("line {number} €😀\r\n")
}

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("usage: verify_large_navigation <new file>")?;
    let fixture = write_fixture(Path::new(&path))?;
    let reader = PositionedReader::open(&fixture.0, ReadLimits::default())?;
    let encoding = detect_source_encoding(&reader, EncodingChoice::Detect)?;
    let len = reader.current_len()?;

    let started = Instant::now();
    let generation = FileGeneration::FIRST;
    let mut index = FollowedIndex::new(generation, CheckpointInterval::default(), encoding);
    let mut buf = vec![0; CHUNK];
    let mut at = 0_u64;
    while let ControlFlow::Continue(read) = read_chunk(&reader, at, &mut buf)? {
        index.append(generation, &buf[..read])?;
        at += read as u64;
    }
    println!(
        "indexed {len} bytes in {:.1} s",
        started.elapsed().as_secs_f64()
    );

    let source = IndexedSource {
        source: SourceId::from_raw(1),
        generation,
        index: &index,
        reader: &reader,
    };
    let mut scanner = LineScanner::new(CHUNK)?;
    let started = Instant::now();
    // The giant line is LINES + 1, so the far lines start at LINES + 2.
    let mut expected = FAR;
    let mut far_lines = Vec::new();
    for number in LINES + 2..=2 * LINES + 1 {
        let LineTarget::At(found) = go_to_line(&source, &mut scanner, number)? else {
            return Err(format!("line {number} was not found").into());
        };
        check(found.offset.get() == expected, "start of a far line")?;
        // Inside the last character of the line: 4 bytes before CR LF.
        let inside = expected + line(number).len() as u64 - 3;
        let target = go_to_offset(&source, &mut scanner, ByteOffset::new(inside))?;
        let wanted = OffsetTarget::At {
            line: found,
            character: ByteOffset::new(inside - 3),
        };
        check(target == wanted, "offset inside a character")?;
        expected += line(number).len() as u64;
        far_lines.push(found);
    }
    check(expected == len, "length")?;
    println!(
        "{LINES} lines and offsets beyond {FAR} found in {:.1} s",
        started.elapsed().as_secs_f64()
    );

    let (Some(first), Some(last)) = (far_lines.first(), far_lines.last()) else {
        return Err("no lines".into());
    };
    let copy = |selection: &Selection| {
        let never = CancellationToken::new();
        let limit = CopyLimit::default();
        copy_selection(&reader, encoding, generation, selection, limit, &never)
    };
    let selected = select_lines(&source, &mut scanner, last, first)?.ok_or("cancelled")?;
    let CopyOutcome::Copied(copied) = copy(&selected)? else {
        return Err("cancelled".into());
    };
    let written: String = (LINES + 2..=2 * LINES + 1).map(line).collect();
    check(
        copied.text == written && copied.replaced == 0,
        "copied text",
    )?;

    let all = Selection::all(source.source, generation, encoding, len);
    let refused = matches!(copy(&all), Err(SelectionError::TooLarge { bytes, .. }) if bytes == len);
    check(refused, "copying everything is refused")?;
    println!("selection and copy beyond {FAR} match; all checks passed");
    Ok(())
}

fn check(holds: bool, what: &str) -> Result<(), String> {
    if holds {
        Ok(())
    } else {
        Err(format!("wrong: {what}"))
    }
}

fn read_chunk(
    reader: &PositionedReader,
    at: u64,
    buf: &mut [u8],
) -> Result<ControlFlow<(), usize>, Box<dyn Error>> {
    Ok(match reader.read_at(ByteOffset::new(at), buf)? {
        0 => ControlFlow::Break(()),
        read => ControlFlow::Continue(read),
    })
}

fn write_fixture(path: &Path) -> Result<Fixture, Box<dyn Error>> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let fixture = Fixture(path.to_owned());
    let status = Command::new("fsutil")
        .args(["sparse", "setflag"])
        .arg(path)
        .status()?;
    check(status.success(), "fsutil sparse setflag")?;
    let near: String = (1..=LINES).map(line).collect();
    file.write_all(near.as_bytes())?;
    file.seek(SeekFrom::Start(FAR - 1))?;
    file.write_all(b"\n")?;
    let far: String = (LINES + 2..=2 * LINES + 1).map(line).collect();
    file.write_all(far.as_bytes())?;
    file.sync_all()?;
    Ok(fixture)
}
