//! Shared helpers: a view on a real file, whose tasks run when the test lets
//! them.

use std::fmt::Display;
use std::fs;
use std::io::Write;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_app::{IndexedSource, RowAnswer, RowLimits, RowRequest, RowSlot, RowView, read_rows};
use logsy_index::{CheckpointInterval, FollowedIndex, IndexError};
use logsy_io::{
    EncodingChoice, PositionedReader, ReadLimits, ResolvedEncoding, detect_source_encoding,
};
use logsy_model::{ByteOffset, CancellationToken, FileGeneration, SourceId};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

pub const FIRST: FileGeneration = FileGeneration::FIRST;

/// A log file, removed when dropped, and a view of ten rows on it.
pub struct Viewer {
    pub path: PathBuf,
    pub reader: PositionedReader,
    pub encoding: ResolvedEncoding,
    pub index: FollowedIndex,
    pub view: RowView,
    /// Rows of every answer so far.
    pub rows_read: usize,
}

impl Viewer {
    /// Nothing is indexed yet.
    pub fn new(contents: &[u8]) -> Self {
        Self::with_limits(contents, RowLimits::default())
    }

    pub fn with_limits(contents: &[u8], limits: RowLimits) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-app-rows-{}-{}.log",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::write(&path, contents));
        let reader = must(PositionedReader::open(&path, ReadLimits::default()));
        let encoding = must(detect_source_encoding(&reader, EncodingChoice::Detect));
        let interval = must(CheckpointInterval::new(16));
        let len = must(reader.current_len());
        let mut view = RowView::new(FIRST, encoding, len, limits);
        view.resize(10);
        Self {
            index: FollowedIndex::new(FIRST, interval, encoding),
            path,
            reader,
            encoding,
            view,
            rows_read: 0,
        }
    }

    pub fn indexed(contents: &[u8]) -> Self {
        let mut viewer = Self::new(contents);
        viewer.index_all();
        viewer
    }

    /// Indexes what the file holds now.
    pub fn index_all(&mut self) {
        let mut index = must(self.index.index(FIRST)).clone();
        let before = index.indexed_bytes();
        must(logsy_index::build_index(
            &self.reader,
            &mut index,
            4096,
            |_| ControlFlow::Continue(()),
        ));
        let mut at = before;
        let mut piece = vec![0; 64 * 1024];
        while at < index.indexed_bytes() {
            let read = must(self.reader.read_at(ByteOffset::new(at), &mut piece));
            must(self.index.append(FIRST, &piece[..read]));
            at += read as u64;
        }
        self.view
            .source_grew(index.indexed_bytes(), index.indexed_bytes());
    }

    pub fn append(&self, text: &[u8]) {
        let mut file = must(fs::OpenOptions::new().append(true).open(&self.path));
        must(file.write_all(text));
    }

    /// Runs the task for `request`, with the parts it sends before its answer.
    pub fn run(&self, request: &RowRequest) -> Result<Vec<RowAnswer>, IndexError> {
        let source = IndexedSource {
            source: SourceId::from_raw(1),
            generation: FIRST,
            index: &self.index,
            reader: &self.reader,
        };
        let mut answers = Vec::new();
        let cancel = CancellationToken::new();
        let last = read_rows(&source, request, &cancel, |part| answers.push(part))?;
        answers.extend(last);
        Ok(answers)
    }

    /// Does the next thing that the view asks for. `false` if it needs
    /// nothing.
    pub fn step(&mut self) -> bool {
        let Some(request) = self.view.next_request() else {
            return false;
        };
        for answer in must(self.run(&request)) {
            self.rows_read += answer.rows.len();
            self.view.accept(answer);
        }
        self.view.finished(&request, false);
        true
    }

    /// Runs tasks until the view needs nothing more.
    pub fn settle(&mut self) {
        for _ in 0..50 {
            if !self.step() {
                return;
            }
        }
        panic!("the view never has enough");
    }

    /// The window as text: each row with its line number, `?` for one that is
    /// not known, and `...` for a row that is being read.
    pub fn shown(&self) -> Vec<String> {
        self.view
            .window()
            .iter()
            .map(|slot| match slot {
                RowSlot::Read { row, line } => {
                    let line = line.map_or("?".to_owned(), |line| line.to_string());
                    format!("{line} {}", row.text())
                }
                RowSlot::Waiting => "...".to_owned(),
            })
            .collect()
    }

    /// The numbers of the first and last line shown, once settled.
    pub fn settled_lines(&mut self) -> (String, String) {
        self.settle();
        let shown = self.shown();
        let number = |row: Option<&String>| {
            row.and_then(|row| row.split(' ').next())
                .unwrap_or("none")
                .to_owned()
        };
        (number(shown.first()), number(shown.last()))
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// `count` lines, each with its number.
pub fn lines(count: usize) -> Vec<u8> {
    (1..=count)
        .flat_map(|line| format!("line {line}\n").into_bytes())
        .collect()
}

/// Where 1-based `line` starts in `contents`.
pub fn start_of(contents: &[u8], line: usize) -> u64 {
    contents
        .split_inclusive(|byte| *byte == b'\n')
        .take(line - 1)
        .map(<[u8]>::len)
        .sum::<usize>() as u64
}
