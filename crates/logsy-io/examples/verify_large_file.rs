//! Opt-in verification of the positioned reader against a large file, such as
//! the 100 GB `log-gen` fixture. Not run by `cargo test` or CI.
//!
//! ```powershell
//! cargo run --release -p log-gen -- file D:\datasets\app-100g.log --size 100G
//! cargo run --release -p logsy-io --example verify_large_file -- D:\datasets\app-100g.log
//! ```
//!
//! It compares sampled reads (including both sides of every 4 GiB boundary and
//! the last bytes) against independent `std` reads, then reads the whole file
//! sequentially in bounded chunks and checks the byte total. It prints the
//! physical line count, to compare with the `log-gen` summary, and the
//! throughput. Exits with an error on the first mismatch.

use std::error::Error;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::Instant;

use logsy_io::{PositionedReader, ReadLimits};
use logsy_model::ByteOffset;

/// Bytes compared at each sampled offset.
const SAMPLE_LEN: usize = 4096;
/// Pseudo-random sampled offsets, in addition to the boundaries.
const RANDOM_SAMPLES: usize = 256;
const FOUR_GIB: u64 = 1 << 32;

fn main() -> Result<(), Box<dyn Error>> {
    let path: PathBuf = std::env::args_os()
        .nth(1)
        .ok_or("usage: verify_large_file <path>")?
        .into();
    let reader = PositionedReader::open(&path, ReadLimits::default())?;
    let len = reader.current_len()?;
    println!("file: {} ({len} bytes)", path.display());

    let offsets = sample_offsets(len);
    let mut independent = File::open(&path)?;
    let mut ours = vec![0_u8; SAMPLE_LEN];
    let mut theirs = vec![0_u8; SAMPLE_LEN];
    for &offset in &offsets {
        let read = reader.read_at(ByteOffset::new(offset), &mut ours)?;
        independent.seek(SeekFrom::Start(offset))?;
        let expected = read_up_to(&mut independent, &mut theirs)?;
        if read != expected || ours[..read] != theirs[..expected] {
            return Err(format!("mismatch at offset {offset}").into());
        }
    }
    println!("sampled reads: {} offsets match std", offsets.len());

    let started = Instant::now();
    let mut buf = vec![0_u8; ReadLimits::default().max_read_len()];
    let mut offset = 0_u64;
    let mut lines = 0_u64;
    loop {
        let read = reader.read_at(ByteOffset::new(offset), &mut buf)?;
        if read == 0 {
            break;
        }
        lines += buf[..read].iter().filter(|&&byte| byte == b'\n').count() as u64;
        offset += read as u64;
    }
    let seconds = started.elapsed().as_secs_f64();
    if offset != len {
        return Err(format!("sequential pass read {offset} bytes, expected {len}").into());
    }
    println!("sequential pass: {offset} bytes, {lines} LF-terminated lines");
    println!(
        "elapsed {seconds:.1} s, {:.0} MB/s (cache state not controlled)",
        offset as f64 / seconds / 1e6
    );
    Ok(())
}

/// Start, end, both sides of every 4 GiB boundary and pseudo-random offsets.
fn sample_offsets(len: u64) -> Vec<u64> {
    let mut offsets = vec![
        0,
        len.saturating_sub(1),
        len.saturating_sub(SAMPLE_LEN as u64 / 2),
    ];
    let mut boundary = FOUR_GIB;
    while boundary < len {
        offsets.push(boundary - SAMPLE_LEN as u64 / 2);
        offsets.push(boundary);
        boundary += FOUR_GIB;
    }
    // SplitMix64 with a fixed seed, so runs are repeatable.
    let mut state = 0x5EED_u64;
    for _ in 0..RANDOM_SAMPLES {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^= mixed >> 31;
        offsets.push(mixed.checked_rem(len).unwrap_or(0));
    }
    offsets
}

/// Reads until `buf` is full or the file ends.
fn read_up_to(file: &mut File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        let read = file.read(&mut buf[filled..])?;
        if read == 0 {
            break;
        }
        filled += read;
    }
    Ok(filled)
}
