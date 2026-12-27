//! Chart data as CSV. Every export is read back with an independent
//! RFC 4180 reader and compared with the engine's data. Built as one test
//! binary so the shared helpers compile once.

mod csv_reader;
mod destinations;
mod distributions;
mod frequency;
mod metric_series;
mod selection;
mod several;
mod spreadsheet_safety;
mod support;
