use crate::{FileMask, WalkError};

/// Default most files one walk returns, **provisional until benchmarked**.
pub const DEFAULT_MAX_WALK_FILES: usize = 10_000;

/// Largest configurable file limit.
pub const MAX_WALK_FILES: usize = 1_000_000;

/// What [`walk_directory`](crate::walk_directory) collects, validated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WalkOptions {
    include: Vec<FileMask>,
    exclude: Vec<FileMask>,
    recursive: bool,
    max_files: usize,
}

impl WalkOptions {
    /// Files whose names match any `include` mask (any file when there is
    /// none) and no `exclude` mask; folders whose names match an `exclude`
    /// mask are not entered. Subfolders are entered only when `recursive`.
    /// The walk returns at most `max_files` files and counts the rest.
    ///
    /// # Errors
    ///
    /// Returns [`WalkError::InvalidMaxFiles`] if `max_files` is outside
    /// `1..=MAX_WALK_FILES`.
    pub fn new(
        include: Vec<FileMask>,
        exclude: Vec<FileMask>,
        recursive: bool,
        max_files: usize,
    ) -> Result<Self, WalkError> {
        if !(1..=MAX_WALK_FILES).contains(&max_files) {
            return Err(WalkError::InvalidMaxFiles {
                requested: max_files,
                max: MAX_WALK_FILES,
            });
        }
        Ok(Self {
            include,
            exclude,
            recursive,
            max_files,
        })
    }

    pub(crate) fn wants_file(&self, name: &str) -> bool {
        !self.is_excluded(name)
            && (self.include.is_empty() || self.include.iter().any(|mask| mask.matches(name)))
    }

    pub(crate) fn wants_folder(&self, name: &str) -> bool {
        self.recursive && !self.is_excluded(name)
    }

    /// The most files that the walk returns.
    pub fn max_files(&self) -> usize {
        self.max_files
    }

    /// The same choice, returning at most `most` files, but at least one.
    pub fn limited_to(self, most: usize) -> Self {
        Self {
            max_files: self.max_files.min(most.max(1)),
            ..self
        }
    }

    fn is_excluded(&self, name: &str) -> bool {
        self.exclude.iter().any(|mask| mask.matches(name))
    }
}

/// Every file of the folder itself: no masks, no subfolders, and the default
/// file limit. Recursion is always an explicit choice.
impl Default for WalkOptions {
    fn default() -> Self {
        Self {
            include: Vec::new(),
            exclude: Vec::new(),
            recursive: false,
            max_files: DEFAULT_MAX_WALK_FILES,
        }
    }
}
