use std::collections::{BTreeMap, BTreeSet};

use crate::CheckError;

/// Data or code of others inside Logsy that is not a package of its own.
pub(crate) struct Vendored {
    pub(crate) what: String,
    pub(crate) licence: String,
    /// The file with the licence text, relative to the workspace root.
    pub(crate) text_path: String,
}

/// The reviewed policy: allowed licences, and exceptions with their approval.
///
/// One entry on each line, its fields separated by `|`. Lines that start with
/// `#` are comments.
///
/// ```text
/// allow     | LICENCE
/// except    | LICENCE | CRATE | APPROVAL
/// vendored  | WHAT | LICENCE | PATH OF THE TEXT | APPROVAL
/// leave-out | CRATE | FILE NAME | REASON
/// ```
///
/// `except` allows one licence for one crate and never for another. `vendored`
/// names something that is in Logsy but is not a package. `leave-out` keeps the
/// text of a licence that Logsy does not use out of the notices.
#[derive(Default)]
pub struct LicencePolicy {
    allowed: BTreeSet<String>,
    /// Licences by crate.
    exceptions: BTreeMap<String, BTreeSet<String>>,
    vendored: Vec<Vendored>,
    /// Reasons by crate and file name.
    left_out: BTreeMap<(String, String), String>,
}

impl LicencePolicy {
    /// Reads a policy file.
    ///
    /// # Errors
    ///
    /// Returns [`CheckError::Policy`] with the line of the first entry that is
    /// malformed, repeated or without an approval.
    pub fn parse(text: &str) -> Result<Self, CheckError> {
        let mut policy = Self::default();
        for (index, raw_line) in text.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            policy.add(line).map_err(|reason| CheckError::Policy {
                line: index + 1,
                reason,
            })?;
        }
        Ok(policy)
    }

    fn add(&mut self, line: &str) -> Result<(), String> {
        let fields: Vec<&str> = line.split('|').map(str::trim).collect();
        if fields.iter().any(|field| field.is_empty()) {
            return Err("an empty field".to_owned());
        }
        let is_new = match fields.as_slice() {
            ["allow", licence] => self.allowed.insert((*licence).to_owned()),
            ["except", licence, crate_name, _approval] => {
                if self.allowed.contains(*licence) {
                    return Err(format!("{licence} is allowed for every crate already"));
                }
                self.exceptions
                    .entry((*crate_name).to_owned())
                    .or_default()
                    .insert((*licence).to_owned())
            }
            ["vendored", what, licence, text_path, _approval] => {
                let is_new = self.vendored.iter().all(|known| known.what != *what);
                self.vendored.push(Vendored {
                    what: (*what).to_owned(),
                    licence: (*licence).to_owned(),
                    text_path: (*text_path).to_owned(),
                });
                is_new
            }
            ["leave-out", crate_name, file, reason] => self
                .left_out
                .insert(
                    ((*crate_name).to_owned(), (*file).to_owned()),
                    (*reason).to_owned(),
                )
                .is_none(),
            _ => {
                return Err(format!(
                    "{line:?} is no known entry, or has the wrong number of fields"
                ));
            }
        };
        if is_new {
            Ok(())
        } else {
            Err("a repeated entry".to_owned())
        }
    }

    /// Whether `crate_name` may be used under `licence`.
    pub(crate) fn allows(&self, crate_name: &str, licence: &str) -> bool {
        self.allowed.contains(licence)
            || self
                .exceptions
                .get(crate_name)
                .is_some_and(|licences| licences.contains(licence))
    }

    pub(crate) fn crates_with_exceptions(&self) -> impl Iterator<Item = &str> {
        self.exceptions.keys().map(String::as_str)
    }

    pub(crate) fn vendored(&self) -> &[Vendored] {
        &self.vendored
    }

    /// Why the file of this crate is left out of the notices, if it is.
    pub(crate) fn left_out(&self, crate_name: &str, file: &str) -> Option<&str> {
        self.left_out
            .get(&(crate_name.to_owned(), file.to_owned()))
            .map(String::as_str)
    }
}
