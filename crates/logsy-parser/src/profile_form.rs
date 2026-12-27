//! A profile as the parts a form edits, read from a profile's text and
//! written back as one (UI redesign phase 6), and the text of a copy of a
//! profile under a new name.
//!
//! The form holds what is typed, right or wrong: reading it checks the TOML,
//! the schema version, the keys and their types, but compiles no pattern and
//! reads no format, so a text whose pattern the engine refuses still opens in
//! the form, where the mistake is shown at its field. What
//! [`ProfileForm::to_text`] writes is read by
//! [`ParserProfile::parse`](crate::ParserProfile::parse) as the same
//! profile, but without the comments and layout of a text typed by hand.

use logsy_document::{DocumentWriter, Section, read_document, toml_string};

use crate::profile_mapping::{
    FIELD_KEYS, MAX_NAME_CHARS, MULTILINE_KEYS, ROOT_KEYS, SEVERITY_KEYS, TIMESTAMP_KEYS,
};
use crate::{
    FieldType, PROFILE_SCHEMA_VERSION, ProfileError, ProfileLimits, RecordBoundary, TimestampFormat,
};

/// A profile's parts as a form shows them. An empty text means the part is
/// not given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileForm {
    /// `name`.
    pub name: String,
    /// `timestamp.pattern`.
    pub time_pattern: String,
    /// `timestamp.format`.
    pub time_format: String,
    /// `timestamp.timezone`.
    pub time_zone: String,
    /// `severity.pattern`.
    pub level_pattern: String,
    /// `[[fields]]`, in their order.
    pub fields: Vec<FieldForm>,
    /// `multiline.strategy`, as written: `every_line` or
    /// `timestamp_boundary`.
    pub grouping: String,
}

/// One field of a [`ProfileForm`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldForm {
    /// `name`.
    pub name: String,
    /// `pattern`.
    pub pattern: String,
    /// `type`, as written: `string`, `integer` or `float`.
    pub value_type: String,
    /// `unit`, as written, or empty for none.
    pub unit: String,
}

impl FieldForm {
    /// A text field named `name` whose pattern is still to be written.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            value_type: FieldType::String.name().to_owned(),
            ..Self::default()
        }
    }
}

impl ProfileForm {
    /// A form with only a name: every line its own event, nothing read yet.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            grouping: RecordBoundary::EveryLine.name().to_owned(),
            ..Self::default()
        }
    }

    /// The form of a profile's `text`. A part the text leaves out is empty,
    /// a field without `type` is `string` and events without `[multiline]`
    /// are every line.
    ///
    /// # Errors
    ///
    /// The [`ProfileError`] of a text above the size limit, invalid TOML,
    /// another schema version, or a key that is unknown, missing or of the
    /// wrong type, with its dotted path and its place in the text.
    pub fn read(text: &str, limits: &ProfileLimits) -> Result<Self, ProfileError> {
        read_document(
            text,
            limits.max_profile_len(),
            PROFILE_SCHEMA_VERSION,
            read_root,
        )
    }

    /// Whether the form shows the time zone: when the time format reads no
    /// offset (`%z`) and no Unix seconds (`%s`), or when a zone is given,
    /// so that it can be taken out.
    pub fn asks_for_time_zone(&self) -> bool {
        let zoneless =
            TimestampFormat::parse(&self.time_format).is_ok_and(|format| !format.has_offset());
        zoneless || !self.time_zone.is_empty()
    }

    /// Whether the time format is valid and reads an offset (`%z`) or Unix
    /// seconds (`%s`), so that no time zone is needed.
    pub fn reads_offset(&self) -> bool {
        TimestampFormat::parse(&self.time_format).is_ok_and(|format| format.has_offset())
    }

    /// The profile's text: one key per line, in the order of
    /// `docs/how-it-works/parser-profiles.html`.
    pub fn to_text(&self) -> String {
        let mut writer = DocumentWriter::new(PROFILE_SCHEMA_VERSION);
        writer.string("name", &self.name);
        let has_time = [&self.time_pattern, &self.time_format, &self.time_zone]
            .iter()
            .any(|part| !part.is_empty());
        if has_time {
            writer.table("timestamp");
            writer.string("pattern", &self.time_pattern);
            writer.string("format", &self.time_format);
            if !self.time_zone.is_empty() {
                writer.string("timezone", &self.time_zone);
            }
        }
        if !self.level_pattern.is_empty() {
            writer.table("severity");
            writer.string("pattern", &self.level_pattern);
        }
        for field in &self.fields {
            writer.array_item("fields");
            writer.string("name", &field.name);
            writer.string("pattern", &field.pattern);
            if !field.value_type.is_empty() {
                writer.string("type", &field.value_type);
            }
            if !field.unit.is_empty() {
                writer.string("unit", &field.unit);
            }
        }
        if !self.grouping.is_empty() {
            writer.table("multiline");
            writer.string("strategy", &self.grouping);
        }
        writer.finish()
    }
}

fn read_root(root: &Section<'_, '_>) -> Result<ProfileForm, ProfileError> {
    root.reject_unknown_keys(&ROOT_KEYS)?;
    let mut form = ProfileForm::new(root.required_string("name")?.value);
    if let Some(section) = root.table("timestamp")? {
        section.reject_unknown_keys(&TIMESTAMP_KEYS)?;
        form.time_pattern = text_of(&section, "pattern")?;
        form.time_format = text_of(&section, "format")?;
        form.time_zone = text_of(&section, "timezone")?;
    }
    if let Some(section) = root.table("severity")? {
        section.reject_unknown_keys(&SEVERITY_KEYS)?;
        form.level_pattern = text_of(&section, "pattern")?;
    }
    for section in root.tables("fields")?.0 {
        section.reject_unknown_keys(&FIELD_KEYS)?;
        let mut field = FieldForm::new(&text_of(&section, "name")?);
        field.pattern = text_of(&section, "pattern")?;
        if let Some(kind) = section.string("type")? {
            kind.value.clone_into(&mut field.value_type);
        }
        field.unit = text_of(&section, "unit")?;
        form.fields.push(field);
    }
    if let Some(section) = root.table("multiline")? {
        section.reject_unknown_keys(&MULTILINE_KEYS)?;
        form.grouping = text_of(&section, "strategy")?;
    }
    Ok(form)
}

/// The string at `key`, or an empty one if it is not there.
fn text_of(section: &Section<'_, '_>, key: &str) -> Result<String, ProfileError> {
    let value = section.string(key)?;
    Ok(value
        .map(|value| value.value.to_owned())
        .unwrap_or_default())
}

/// The text of a profile named "Copy of" its name, at most as long as a
/// name may be, and otherwise exactly `text`, its comments included.
///
/// # Errors
///
/// The [`ProfileError`] of a text that is above the size limit, not TOML,
/// of another schema version or without a name.
pub fn copy_profile_text(text: &str, limits: &ProfileLimits) -> Result<String, ProfileError> {
    let (name, span) = read_document(
        text,
        limits.max_profile_len(),
        PROFILE_SCHEMA_VERSION,
        |root| {
            let name = root.required_string("name")?;
            Ok::<_, ProfileError>((name.value.to_owned(), name.span))
        },
    )?;
    let copy: String = format!("Copy of {name}")
        .chars()
        .take(MAX_NAME_CHARS)
        .collect();
    let mut written = String::with_capacity(text.len() + 8);
    written.push_str(text.get(..span.start).unwrap_or_default());
    written.push_str(&toml_string(&copy));
    written.push_str(text.get(span.end..).unwrap_or_default());
    Ok(written)
}
