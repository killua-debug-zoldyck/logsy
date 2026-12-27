use rusqlite::Row;
use rusqlite::types::FromSql;

use logsy_model::{ByteOffset, FileGeneration};
use logsy_parser::UtcTimestamp;

use super::state_check::StateProblem;

/// Why a stored investigation could not be read.
pub(crate) enum ReadFailure {
    /// SQLite reported it.
    Database(rusqlite::Error),
    /// A value is not one that Logsy writes.
    Problem(StateProblem),
}

impl From<rusqlite::Error> for ReadFailure {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

impl From<StateProblem> for ReadFailure {
    fn from(problem: StateProblem) -> Self {
        Self::Problem(problem)
    }
}

/// The cells of one row, read with the checks every stored value needs. A
/// problem names the row and the column.
pub(crate) struct Cells<'r, 's> {
    row: &'r Row<'s>,
    at: String,
}

impl<'r, 's> Cells<'r, 's> {
    /// The cells of `row`, which is called `at`, such as `sources[2]`.
    pub(crate) fn new(row: &'r Row<'s>, at: String) -> Self {
        Self { row, at }
    }

    /// The problem that `column` has.
    pub(crate) fn problem(&self, column: &str, reason: &str) -> ReadFailure {
        StateProblem::new(format!("{}.{column}", self.at), reason).into()
    }

    /// A value of SQLite's own types.
    pub(crate) fn value<T: FromSql>(&self, column: &str) -> Result<T, ReadFailure> {
        Ok(self.row.get(column)?)
    }

    /// An integer that fits `T`.
    pub(crate) fn number<T: TryFrom<i64>>(&self, column: &str) -> Result<T, ReadFailure> {
        self.optional_number(column)?
            .ok_or_else(|| self.problem(column, "it is missing"))
    }

    pub(crate) fn optional_number<T: TryFrom<i64>>(
        &self,
        column: &str,
    ) -> Result<Option<T>, ReadFailure> {
        let value: Option<i64> = self.value(column)?;
        value
            .map(|value| T::try_from(value).map_err(|_| self.problem(column, "it is out of range")))
            .transpose()
    }

    /// 0 or 1.
    pub(crate) fn flag(&self, column: &str) -> Result<bool, ReadFailure> {
        match self.value(column)? {
            0_i64 => Ok(false),
            1 => Ok(true),
            _ => Err(self.problem(column, "it must be 0 or 1")),
        }
    }

    /// A name that `find` knows.
    pub(crate) fn named<T>(
        &self,
        column: &str,
        find: impl Fn(&str) -> Option<T>,
    ) -> Result<T, ReadFailure> {
        let name: String = self.value(column)?;
        find(&name).ok_or_else(|| self.problem(column, "it is not a name that Logsy writes"))
    }

    pub(crate) fn optional_named<T>(
        &self,
        column: &str,
        find: impl Fn(&str) -> Option<T>,
    ) -> Result<Option<T>, ReadFailure> {
        let name: Option<String> = self.value(column)?;
        match name {
            Some(_) => self.named(column, find).map(Some),
            None => Ok(None),
        }
    }

    pub(crate) fn optional_generation(
        &self,
        column: &str,
    ) -> Result<Option<FileGeneration>, ReadFailure> {
        let raw = self.optional_number(column)?;
        Ok(raw.map(FileGeneration::from_raw))
    }

    pub(crate) fn optional_offset(&self, column: &str) -> Result<Option<ByteOffset>, ReadFailure> {
        Ok(self.optional_number(column)?.map(ByteOffset::new))
    }

    /// The instant in the columns `<name>_seconds` and `<name>_nanos`.
    pub(crate) fn instant(&self, name: &str) -> Result<Option<UtcTimestamp>, ReadFailure> {
        let seconds = self.value(&format!("{name}_seconds"))?;
        let nanos = self.optional_number(&format!("{name}_nanos"))?;
        match (seconds, nanos) {
            (None, None) => Ok(None),
            (Some(seconds), Some(nanos)) => UtcTimestamp::from_unix(seconds, nanos)
                .map(Some)
                .ok_or_else(|| self.problem(name, "it is not an instant")),
            _ => Err(self.problem(name, "half of it is missing")),
        }
    }
}
