//! The Metrics chart's series as the window drives them with a
//! `Workbench`, on real files, without a window. Built as one test binary so
//! the shared helpers compile once.

mod changes;
mod distributions;
mod export;
mod form;
mod heatmaps;
mod metric_support;
mod session;
mod sources;
// The Events chart's helpers: a workbench over a folder of logs. Not all
// of them are used here.
mod records;
#[allow(dead_code)]
#[path = "../frequency/support.rs"]
mod support;
mod tasks;
mod values;
