//! What the monitor delivered for one source, and the check that every
//! record arrived exactly once.

use std::collections::BTreeMap;

/// The bytes the monitor delivered for one source, one buffer per file
/// generation.
#[derive(Debug, Default)]
pub struct Delivered {
    pub generations: Vec<Vec<u8>>,
}

impl Delivered {
    pub fn append(&mut self, bytes: &[u8]) {
        if self.generations.is_empty() {
            self.generations.push(Vec::new());
        }
        if let Some(current) = self.generations.last_mut() {
            current.extend_from_slice(bytes);
        }
    }

    pub fn reset(&mut self) {
        self.generations.push(Vec::new());
    }

    /// Complete records delivered so far.
    pub fn records(&self) -> u64 {
        self.generations
            .iter()
            .flatten()
            .filter(|byte| **byte == b'\n')
            .count() as u64
    }
}

/// Checks that each generation holds whole records, that each tag's
/// records arrive in order within a generation, and that across all
/// generations every record of `expected` (tag → count) arrived exactly
/// once.
pub fn every_record_exactly_once(delivered: &Delivered, expected: &[(&str, u64)]) {
    let mut seen: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for (index, generation) in delivered.generations.iter().enumerate() {
        assert!(
            generation.is_empty() || generation.ends_with(b"\n"),
            "generation {index} ends inside a record"
        );
        let text = String::from_utf8(generation.clone()).unwrap_or_else(|error| {
            panic!("generation {index} is not UTF-8: {error}");
        });
        let mut last: BTreeMap<&str, u64> = BTreeMap::new();
        for line in text.lines() {
            let (tag, seq) = line
                .split_once('-')
                .unwrap_or_else(|| panic!("generation {index}: malformed record {line:?}"));
            let seq: u64 = seq
                .parse()
                .unwrap_or_else(|_| panic!("generation {index}: malformed record {line:?}"));
            if let Some(previous) = last.insert(tag, seq) {
                assert!(
                    seq > previous,
                    "generation {index}: {tag} record {seq} after {previous}"
                );
            }
            seen.entry(tag.to_owned()).or_default().push(seq);
        }
    }
    for (tag, count) in expected {
        let mut seqs = seen.remove(*tag).unwrap_or_default();
        seqs.sort_unstable();
        let wanted: Vec<u64> = (0..*count).collect();
        if seqs != wanted {
            let duplicates = seqs.windows(2).filter(|pair| pair[0] == pair[1]).count();
            panic!(
                "{tag}: {} records delivered for {count} written ({duplicates} duplicates)",
                seqs.len()
            );
        }
    }
    assert!(seen.is_empty(), "unexpected records: {:?}", seen.keys());
}
