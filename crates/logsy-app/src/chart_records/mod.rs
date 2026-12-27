//! From part of a chart to its records, without drawing: the records
//! that a bucket or stretch counts, the task that finds them, and how far it
//! is.

mod active_records;
mod records_find;

pub use active_records::{ChartRecords, RecordsStage};
pub(crate) use records_find::{RecordPart, RecordsFound, RecordsRequest, run as find};
