use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use crate::BenchError;

/// Win32 `FILE_FLAG_NO_BUFFERING`.
const FILE_FLAG_NO_BUFFERING: u32 = 0x2000_0000;

/// Read size when warming the cache.
const WARMING_CHUNK_LEN: usize = 1024 * 1024;

/// Whether the dataset is in the Windows file cache when a run starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CacheState {
    /// The whole file was read once, untimed, just before the run.
    #[default]
    Warm,
    /// The file was opened once without buffering just before the run, which
    /// makes NTFS drop its cached pages as long as no other handle is open.
    /// This is a documented side effect nobody guarantees, so "cold" is best
    /// effort: compare the figures with a warm run. Caches inside the drive
    /// are not cleared.
    Cold,
}

impl CacheState {
    /// The name used in reports and on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Warm => "warm",
            Self::Cold => "cold",
        }
    }

    /// Puts the file at `path` into this state. The file is only read.
    pub(crate) fn prepare(self, path: &Path) -> Result<(), BenchError> {
        let prepared = match self {
            Self::Warm => read_through(path),
            Self::Cold => OpenOptions::new()
                .read(true)
                .custom_flags(FILE_FLAG_NO_BUFFERING)
                .open(path)
                .map(drop),
        };
        prepared.map_err(|source| BenchError::Dataset {
            path: path.to_owned(),
            source,
        })
    }
}

fn read_through(path: &Path) -> io::Result<()> {
    let mut file = File::open(path)?;
    let mut buffer = vec![0; WARMING_CHUNK_LEN];
    while file.read(&mut buffer)? > 0 {}
    Ok(())
}
