use std::num::NonZeroU64;

use logsy_document::{DocumentWriter, KeyLocation, Located, Section, read_versioned_document};
use logsy_model::{MAX_REORDER_WINDOW_MS, MAX_RESULT_CAP};

use crate::settings_error::SettingsProblem;
use crate::{MAX_SETTINGS_LEN, MAX_WALK_FILES};

/// The `settings.toml` schema version this Logsy writes. It reads version 1
/// too, which has no `[reader]` table.
pub const SETTINGS_SCHEMA_VERSION: u32 = 2;

/// The first schema version that has the `[reader]` table.
const READER_VERSION: u32 = 2;

/// The longest name of a log font, in characters. Font names are far
/// shorter; this bounds what a damaged file can hand to the font lookup.
pub const MAX_FONT_NAME_CHARS: usize = 64;

/// Largest `bookmarks.max_bookmarks`: the most bookmarks a session can be
/// set to hold. The bookmark list in `logsy-app` uses this same ceiling, so a
/// value that loads can always be applied.
pub const MAX_BOOKMARKS_CEILING: usize = 1_000_000;

/// The user's preferences, as stored in `settings.toml`.
///
/// `None` means the user has not chosen: Logsy's own default applies, and
/// nothing is written, so a default that changes in a later version is not
/// frozen in the file. Preferences hold no log text and no investigation
/// data, which lives in the workspace.
///
/// Values are checked when loaded and when saved. Each limit is checked
/// against the ceiling of the type it configures, so a value that loads can
/// be applied; the reader's font size and line gap are clamped by the view.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// `folders.max_files`: the most files one folder walk returns
    /// ([`WalkOptions`](crate::WalkOptions)), at most [`MAX_WALK_FILES`].
    pub max_folder_files: Option<NonZeroU64>,
    /// `search.result_cap`: the most matches kept for display, at most
    /// [`MAX_RESULT_CAP`].
    pub result_cap: Option<NonZeroU64>,
    /// `timeline.reorder_window_ms`: how far out of order events of one
    /// source are re-sorted silently, in milliseconds, at most
    /// [`MAX_REORDER_WINDOW_MS`]. Zero re-sorts none.
    pub reorder_window_ms: Option<u64>,
    /// `bookmarks.max_bookmarks`: the most bookmarks in a session, at most
    /// [`MAX_BOOKMARKS_CEILING`].
    pub max_bookmarks: Option<NonZeroU64>,
    /// `reader.log_font`: the name of the font for log text, of 1 to
    /// [`MAX_FONT_NAME_CHARS`] characters. Whether Windows has it is checked
    /// when it is applied.
    pub log_font: Option<String>,
    /// `reader.font_size`: the size of log text in logical pixels. The view
    /// clamps it to the sizes it allows.
    pub log_font_size: Option<NonZeroU64>,
    /// `reader.line_gap`: the space between two lines of log text, in
    /// logical pixels. The view clamps it to the gaps it allows.
    pub line_gap: Option<u64>,
    /// `reader.wrap`: whether long lines wrap at the edge of the view.
    pub wrap_lines: Option<bool>,
}

/// The table of the reader's preferences, which holds several keys.
const READER: &str = "reader";
const LOG_FONT: &str = "log_font";
const FONT_SIZE: Preference = Preference {
    table: READER,
    key: "font_size",
    min: 1,
    max: i64::MAX as u64,
};
const LINE_GAP: Preference = Preference {
    table: READER,
    key: "line_gap",
    min: 0,
    max: i64::MAX as u64,
};
const WRAP: &str = "wrap";

/// Where an integer preference is stored, and the values it may have.
/// Loading and saving share the range, so whatever is saved loads back.
struct Preference {
    /// Its table. Outside `[reader]`, the table holds only this key.
    table: &'static str,
    key: &'static str,
    min: u64,
    /// At most `i64::MAX`, the largest TOML integer.
    max: u64,
}

const MAX_FOLDER_FILES: Preference = Preference {
    table: "folders",
    key: "max_files",
    min: 1,
    max: MAX_WALK_FILES as u64,
};
const RESULT_CAP: Preference = Preference {
    table: "search",
    key: "result_cap",
    min: 1,
    max: MAX_RESULT_CAP,
};
const REORDER_WINDOW_MS: Preference = Preference {
    table: "timeline",
    key: "reorder_window_ms",
    min: 0,
    max: MAX_REORDER_WINDOW_MS,
};
const MAX_BOOKMARKS: Preference = Preference {
    table: "bookmarks",
    key: "max_bookmarks",
    min: 1,
    max: MAX_BOOKMARKS_CEILING as u64,
};

impl Settings {
    /// Parses a settings file's text, of schema version 1 or 2.
    pub(crate) fn parse(text: &str) -> Result<Self, SettingsProblem> {
        let versions = 1..=SETTINGS_SCHEMA_VERSION;
        read_versioned_document(text, MAX_SETTINGS_LEN, versions, |root, version| {
            let mut tables = vec![
                logsy_document::SCHEMA_VERSION_KEY,
                MAX_FOLDER_FILES.table,
                RESULT_CAP.table,
                REORDER_WINDOW_MS.table,
                MAX_BOOKMARKS.table,
            ];
            if version >= READER_VERSION {
                tables.push(READER);
            }
            root.reject_unknown_keys(&tables)?;
            let mut settings = Self {
                max_folder_files: MAX_FOLDER_FILES.read_alone(root)?.and_then(NonZeroU64::new),
                result_cap: RESULT_CAP.read_alone(root)?.and_then(NonZeroU64::new),
                reorder_window_ms: REORDER_WINDOW_MS.read_alone(root)?,
                max_bookmarks: MAX_BOOKMARKS.read_alone(root)?.and_then(NonZeroU64::new),
                ..Self::default()
            };
            if let Some(reader) = root.table(READER)? {
                reader.reject_unknown_keys(&[LOG_FONT, FONT_SIZE.key, LINE_GAP.key, WRAP])?;
                settings.log_font = read_font_name(&reader)?;
                settings.log_font_size = FONT_SIZE.read(&reader)?.and_then(NonZeroU64::new);
                settings.line_gap = LINE_GAP.read(&reader)?;
                settings.wrap_lines = reader.boolean(WRAP)?.map(|wrap| wrap.value);
            }
            Ok(settings)
        })
    }

    /// The file's text: only the preferences that are set. Refuses a value
    /// that [`parse`](Self::parse) would refuse.
    pub(crate) fn to_text(&self) -> Result<String, SettingsProblem> {
        let mut document = DocumentWriter::new(SETTINGS_SCHEMA_VERSION);
        for (preference, value) in [
            (MAX_FOLDER_FILES, self.max_folder_files.map(NonZeroU64::get)),
            (RESULT_CAP, self.result_cap.map(NonZeroU64::get)),
            (REORDER_WINDOW_MS, self.reorder_window_ms),
            (MAX_BOOKMARKS, self.max_bookmarks.map(NonZeroU64::get)),
        ] {
            if let Some(value) = value {
                document.table(preference.table);
                preference.write(value, &mut document)?;
            }
        }
        self.write_reader(&mut document)?;
        Ok(document.finish())
    }

    fn write_reader(&self, document: &mut DocumentWriter) -> Result<(), SettingsProblem> {
        let size = self.log_font_size.map(NonZeroU64::get);
        let is_set = self.log_font.is_some()
            || size.is_some()
            || self.line_gap.is_some()
            || self.wrap_lines.is_some();
        if !is_set {
            return Ok(());
        }
        document.table(READER);
        if let Some(name) = &self.log_font {
            if !is_font_name(name) {
                return Err(font_name_problem(KeyLocation {
                    key: format!("{READER}.{LOG_FONT}"),
                    at: None,
                }));
            }
            document.string(LOG_FONT, name);
        }
        for (preference, value) in [(FONT_SIZE, size), (LINE_GAP, self.line_gap)] {
            if let Some(value) = value {
                preference.write(value, document)?;
            }
        }
        if let Some(wrap) = self.wrap_lines {
            document.boolean(WRAP, wrap);
        }
        Ok(())
    }
}

fn read_font_name(reader: &Section<'_, '_>) -> Result<Option<String>, SettingsProblem> {
    let Some(Located { value, span }) = reader.string(LOG_FONT)? else {
        return Ok(None);
    };
    if is_font_name(value) {
        Ok(Some(value.to_owned()))
    } else {
        Err(font_name_problem(reader.locate(LOG_FONT, Some(span))))
    }
}

fn is_font_name(name: &str) -> bool {
    (1..=MAX_FONT_NAME_CHARS).contains(&name.chars().count())
}

fn font_name_problem(location: KeyLocation) -> SettingsProblem {
    SettingsProblem::NameLength {
        location,
        max: MAX_FONT_NAME_CHARS,
    }
}

impl Preference {
    /// Its value in the document, if set, from a table that holds only it.
    fn read_alone(&self, root: &Section<'_, '_>) -> Result<Option<u64>, SettingsProblem> {
        let Some(section) = root.table(self.table)? else {
            return Ok(None);
        };
        section.reject_unknown_keys(&[self.key])?;
        self.read(&section)
    }

    /// Its value in its table `section`, if set.
    fn read(&self, section: &Section<'_, '_>) -> Result<Option<u64>, SettingsProblem> {
        let Some(Located { value, span }) = section.integer(self.key)? else {
            return Ok(None);
        };
        match u64::try_from(value) {
            Ok(value) if self.allows(value) => Ok(Some(value)),
            _ => Err(self.out_of_range(section.locate(self.key, Some(span)))),
        }
    }

    fn write(&self, value: u64, document: &mut DocumentWriter) -> Result<(), SettingsProblem> {
        match i64::try_from(value) {
            Ok(integer) if self.allows(value) => {
                document.integer(self.key, integer);
                Ok(())
            }
            _ => Err(self.out_of_range(KeyLocation {
                key: format!("{}.{}", self.table, self.key),
                at: None,
            })),
        }
    }

    fn allows(&self, value: u64) -> bool {
        (self.min..=self.max).contains(&value)
    }

    fn out_of_range(&self, location: KeyLocation) -> SettingsProblem {
        SettingsProblem::OutOfRange {
            location,
            min: self.min,
            max: self.max,
        }
    }
}
