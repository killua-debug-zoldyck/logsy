//! Which of the loaded settings the workbench applies, and how.

use std::error::Error;
use std::fmt;
use std::num::NonZeroUsize;
use std::time::Duration;

use logsy_parser::{MergeConfig, ReorderWindow};
use logsy_platform::{MAX_WALK_FILES, Settings};
use logsy_search::ResultCap;

use crate::{BookmarkLimit, WorkbenchConfig};

/// The workbench's limits for `settings`: Logsy's defaults, with each limit
/// the user set in place of its default. Each takes effect at the next start,
/// since `settings.toml` is read once.
///
/// # Errors
///
/// Returns [`UnappliedSetting`] for a limit above the ceiling of the type it
/// configures. `load_settings` refuses such a file, so this only guards
/// against settings built another way.
pub(crate) fn workbench_config(settings: &Settings) -> Result<WorkbenchConfig, UnappliedSetting> {
    let mut config = WorkbenchConfig::default();
    if let Some(max) = settings.max_bookmarks {
        config.session.bookmarks = BookmarkLimit::new(as_count(max.get()))
            .map_err(|error| UnappliedSetting::new("bookmarks.max_bookmarks", error))?;
    }
    if let Some(max) = settings.max_folder_files {
        let max = NonZeroUsize::new(as_count(max.get())).filter(|max| max.get() <= MAX_WALK_FILES);
        config.session.folder_files = Some(max.ok_or_else(|| {
            UnappliedSetting::new(
                "folders.max_files",
                format!("it must be at most {MAX_WALK_FILES}"),
            )
        })?);
    }
    if let Some(cap) = settings.result_cap {
        config.search.cap = ResultCap::new(cap.get())
            .map_err(|error| UnappliedSetting::new("search.result_cap", error))?;
    }
    if let Some(ms) = settings.reorder_window_ms {
        let merge = config.timeline.merge;
        config.timeline.merge = ReorderWindow::new(Duration::from_millis(ms))
            .and_then(|window| MergeConfig::new(window, merge.max_buffered_events()))
            .map_err(|error| UnappliedSetting::new("timeline.reorder_window_ms", error))?;
    }
    Ok(config)
}

/// A count that does not fit in `usize` is above any ceiling.
fn as_count(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// A setting that the workbench cannot apply, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UnappliedSetting {
    key: &'static str,
    reason: String,
}

impl UnappliedSetting {
    fn new(key: &'static str, reason: impl fmt::Display) -> Self {
        Self {
            key,
            reason: reason.to_string(),
        }
    }
}

impl fmt::Display for UnappliedSetting {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "`{}` cannot be applied: {}",
            self.key, self.reason
        )
    }
}

impl Error for UnappliedSetting {}

#[cfg(test)]
mod tests {
    use std::num::{NonZeroU64, NonZeroUsize};
    use std::time::Duration;

    use logsy_model::{MAX_REORDER_WINDOW_MS, MAX_RESULT_CAP};
    use logsy_parser::{MergeConfig, ReorderWindow};
    use logsy_platform::{MAX_WALK_FILES, Settings};
    use logsy_search::ResultCap;

    use super::workbench_config;
    use crate::{BookmarkLimit, MAX_BOOKMARKS_CEILING, WorkbenchConfig};

    fn with_bookmarks(max: u64) -> Settings {
        Settings {
            max_bookmarks: NonZeroU64::new(max),
            ..Settings::default()
        }
    }

    fn with_folder_files(max: u64) -> Settings {
        Settings {
            max_folder_files: NonZeroU64::new(max),
            ..Settings::default()
        }
    }

    fn with_result_cap(cap: u64) -> Settings {
        Settings {
            result_cap: NonZeroU64::new(cap),
            ..Settings::default()
        }
    }

    fn with_reorder_window(ms: u64) -> Settings {
        Settings {
            reorder_window_ms: Some(ms),
            ..Settings::default()
        }
    }

    #[test]
    fn without_any_limit_the_defaults_are_used() {
        assert_eq!(
            workbench_config(&Settings::default()),
            Ok(WorkbenchConfig::default())
        );
    }

    #[test]
    fn the_bookmark_limit_set_is_the_sessions() {
        for max in [1, 250, MAX_BOOKMARKS_CEILING as u64] {
            let config = workbench_config(&with_bookmarks(max));
            let expected = BookmarkLimit::new(max as usize).map(|bookmarks| {
                let mut config = WorkbenchConfig::default();
                config.session.bookmarks = bookmarks;
                config
            });
            assert_eq!(config.ok(), expected.ok(), "{max}");
        }
    }

    #[test]
    fn the_folder_file_limit_set_is_the_sessions() {
        for max in [1, 500, MAX_WALK_FILES as u64] {
            let mut expected = WorkbenchConfig::default();
            expected.session.folder_files = NonZeroUsize::new(max as usize);
            assert_eq!(
                workbench_config(&with_folder_files(max)),
                Ok(expected),
                "{max}"
            );
        }
    }

    #[test]
    fn the_result_cap_set_is_the_searchs() {
        for cap in [1, 2_000_000, MAX_RESULT_CAP] {
            let config = workbench_config(&with_result_cap(cap));
            let applied = config.map(|config| config.search.cap);
            assert_eq!(applied.ok(), ResultCap::new(cap).ok(), "{cap}");
        }
    }

    #[test]
    fn the_reorder_window_set_is_the_timelines() {
        for ms in [0, 30_000, MAX_REORDER_WINDOW_MS] {
            let config = workbench_config(&with_reorder_window(ms));
            let window = ReorderWindow::new(Duration::from_millis(ms));
            let expected = window.and_then(|window| {
                MergeConfig::new(window, MergeConfig::default().max_buffered_events())
            });
            assert_eq!(
                config.map(|config| config.timeline.merge).ok(),
                expected.ok(),
                "{ms}"
            );
        }
    }

    #[test]
    fn a_limit_that_cannot_be_applied_is_refused_with_its_key_not_dropped() {
        for (settings, key) in [
            (
                with_bookmarks(MAX_BOOKMARKS_CEILING as u64 + 1),
                "bookmarks.max_bookmarks",
            ),
            (with_bookmarks(u64::MAX), "bookmarks.max_bookmarks"),
            (
                with_folder_files(MAX_WALK_FILES as u64 + 1),
                "folders.max_files",
            ),
            (with_result_cap(MAX_RESULT_CAP + 1), "search.result_cap"),
            (with_result_cap(u64::MAX), "search.result_cap"),
            (
                with_reorder_window(MAX_REORDER_WINDOW_MS + 1),
                "timeline.reorder_window_ms",
            ),
            (with_reorder_window(u64::MAX), "timeline.reorder_window_ms"),
        ] {
            let refused = workbench_config(&settings).map(|_| ());
            let message = refused.map_err(|error| error.to_string());
            assert!(
                message.as_ref().is_err_and(|message| message.contains(key)),
                "{key}: {message:?}"
            );
        }
    }
}
