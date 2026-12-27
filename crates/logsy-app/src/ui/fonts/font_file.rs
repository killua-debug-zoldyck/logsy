use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

/// How a TrueType or OpenType font, or a collection of them, starts.
const SIGNATURES: [&[u8]; 4] = [&[0, 1, 0, 0], b"OTTO", b"ttcf", b"true"];

/// Reads a font file, or says why it cannot be used. egui stops the program
/// when a font is no font at all, so that is checked here.
pub(super) fn read(path: &Path) -> Result<Vec<u8>, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    if SIGNATURES.iter().any(|start| bytes.starts_with(start)) {
        Ok(bytes)
    } else {
        Err("the file is not a font".to_owned())
    }
}

/// Whether `path` starts like a font, reading only its first bytes: to list
/// the fonts that can be chosen without loading each one.
pub(super) fn is_font(path: &Path) -> bool {
    let mut start = [0; 4];
    let read = File::open(path).and_then(|mut file| file.read_exact(&mut start));
    read.is_ok() && SIGNATURES.contains(&&start[..])
}
