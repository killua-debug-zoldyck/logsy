//! What is open: the sources and their tabs, without drawing.
//!
//! Every file is opened, recognised and closed in tasks. [`Session`] holds
//! the outcome and answers at once, so the UI thread can own it.

mod all_sources_tabs;
mod closed_tabs;
mod closing;
mod file_job;
mod file_jobs;
mod folder_report;
mod following;
#[cfg(test)]
mod held_session;
#[cfg(test)]
mod independence_tests;
mod metrics_tab;
mod open_sources;
mod restoring;
mod saving;
mod session_config;
mod session_error;
mod session_source;
mod tab;
mod tab_limit;
mod tab_titles;
mod take_answer;
mod timeline_tab;
mod waiting_jobs;

pub use folder_report::FolderReport;
#[cfg(test)]
pub(crate) use held_session::held_session;
pub use metrics_tab::MetricsTab;
pub use open_sources::Session;
pub use saving::SessionSnapshot;
pub use session_config::SessionConfig;
pub use session_error::SessionError;
pub use session_source::{OpenFile, SessionSource, SourceStage};
pub use tab::{SourceTab, Tab, TabContent, TabId, TabPlace};
pub use tab_limit::{DEFAULT_MAX_TABS, MAX_TABS_CEILING, TabLimit};
pub use timeline_tab::TimelineTab;
