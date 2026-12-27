//! Helpers shared by the UI tests.

use std::fmt::Display;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use eframe::egui::{Context, FullOutput, RawInput, Rect, Shape, Ui, pos2, vec2};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-app-ui-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }

    /// Writes a file that starts like a TrueType font.
    pub fn font(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        must(fs::write(&path, [&[0, 1, 0, 0], name.as_bytes()].concat()));
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A window of 1000 x 700 points with these events.
pub fn input(events: Vec<eframe::egui::Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0))),
        events,
        ..Default::default()
    }
}

/// Runs one frame and hands out what it drew.
pub fn frame(ctx: &Context, input: RawInput, draw: impl FnMut(&mut Ui)) -> FullOutput {
    let mut output = ctx.run_ui(input, draw);
    output.textures_delta.clear();
    output
}

/// Every text drawn, from top to bottom and left to right, each with its
/// position.
pub fn texts(output: &FullOutput) -> Vec<(Rect, String)> {
    fn collect(shape: &Shape, found: &mut Vec<(Rect, String)>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, found)),
            Shape::Text(text) => found.push((
                Rect::from_min_size(text.pos, text.galley.size()),
                text.galley.text().to_owned(),
            )),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, &mut found);
    }
    found.sort_by(|(a, _), (b, _)| {
        (a.min.y, a.min.x)
            .partial_cmp(&(b.min.y, b.min.x))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    found
}

/// The drawn texts, joined, to look for a phrase.
pub fn all_text(output: &FullOutput) -> String {
    let texts: Vec<String> = texts(output).into_iter().map(|(_, text)| text).collect();
    texts.join("\n")
}

/// Adds `text` to the file at `path`, which never gets shorter on the way.
pub fn append(path: &std::path::Path, text: &[u8]) {
    let file = fs::OpenOptions::new().append(true).open(path);
    must(file.and_then(|mut file| std::io::Write::write_all(&mut file, text)));
}

/// Moves the file at `path` aside and puts a new one with `contents` in its
/// place. That one is whole when it appears, since Logsy can look at any
/// moment.
pub fn rotate(path: &std::path::Path, contents: impl AsRef<[u8]>) {
    let new = path.with_extension("new");
    must(fs::write(&new, contents));
    must(fs::rename(path, path.with_extension("log.1")));
    must(fs::rename(&new, path));
}
