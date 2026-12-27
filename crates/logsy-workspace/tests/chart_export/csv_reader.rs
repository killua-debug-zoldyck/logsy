//! A strict RFC 4180 reader, written for these tests only and sharing no
//! code with the writer.

use std::collections::BTreeMap;

/// A table: the header row and the data rows, all of one width.
#[derive(Debug)]
pub struct Table {
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    pub fn parse(text: &str) -> Self {
        let mut records = records(text);
        let header = records.remove(0);
        for record in &records {
            assert_eq!(record.len(), header.len(), "{record:?}");
        }
        Self {
            header,
            rows: records,
        }
    }

    /// The cells of the column named `name`.
    pub fn column(&self, name: &str) -> Vec<&str> {
        let index = self
            .header
            .iter()
            .position(|column| column == name)
            .unwrap_or_else(|| panic!("no column {name} in {:?}", self.header));
        self.rows.iter().map(|row| row[index].as_str()).collect()
    }

    /// A two-column table as a map; the keys must not repeat.
    pub fn pairs(&self) -> BTreeMap<&str, &str> {
        let pairs: BTreeMap<_, _> = self
            .rows
            .iter()
            .map(|row| (row[0].as_str(), row[1].as_str()))
            .collect();
        assert_eq!(pairs.len(), self.rows.len(), "repeated key");
        pairs
    }
}

fn records(text: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let (field, after) = match rest.strip_prefix('"') {
            Some(quoted) => quoted_field(quoted),
            None => {
                let end = rest.find([',', '\r', '\n', '"']).unwrap_or(rest.len());
                (rest[..end].to_owned(), &rest[end..])
            }
        };
        record.push(field);
        if let Some(next) = after.strip_prefix(',') {
            rest = next;
            assert!(!rest.is_empty(), "a field is missing at the end");
        } else {
            rest = after
                .strip_prefix("\r\n")
                .unwrap_or_else(|| panic!("expected CRLF before {after:?}"));
            records.push(std::mem::take(&mut record));
        }
    }
    assert!(record.is_empty(), "the last record has no CRLF");
    records
}

/// The field after its opening quote, and what follows its closing quote.
fn quoted_field(text: &str) -> (String, &str) {
    let mut field = String::new();
    let mut rest = text;
    loop {
        let quote = rest.find('"').unwrap_or_else(|| panic!("unclosed quote"));
        field.push_str(&rest[..quote]);
        rest = &rest[quote + 1..];
        match rest.strip_prefix('"') {
            Some(next) => {
                field.push('"');
                rest = next;
            }
            None => return (field, rest),
        }
    }
}
