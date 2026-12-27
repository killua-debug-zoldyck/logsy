use std::ops::RangeInclusive;

use toml::de::DeTable;

use crate::{DocumentError, DocumentErrorKind, SCHEMA_VERSION_KEY, Section, TextLocation};

/// Parses `text` as a document of schema `version` and maps its root table
/// with `map`.
///
/// The size is checked before parsing, and the schema version before `map`
/// runs. `map` should call [`Section::reject_unknown_keys`] on every table,
/// including the root with [`SCHEMA_VERSION_KEY`] among the allowed keys.
///
/// # Errors
///
/// Returns a [`DocumentError`], converted into `E`, for text above `max_len`
/// bytes, invalid TOML, or a missing, mistyped or different schema version,
/// and any error of `map`.
pub fn read_document<T, E: From<DocumentError>>(
    text: &str,
    max_len: usize,
    version: u32,
    map: impl FnOnce(&Section<'_, '_>) -> Result<T, E>,
) -> Result<T, E> {
    read_versioned_document(text, max_len, version..=version, |root, _| map(root))
}

/// As [`read_document`] for a schema that has had several versions: any of
/// `versions` is read, and `map` is told which one the document has, so that
/// it allows only the keys of that version.
///
/// # Errors
///
/// As [`read_document`]. A version outside `versions` is reported with the
/// newest one as the supported version.
pub fn read_versioned_document<T, E: From<DocumentError>>(
    text: &str,
    max_len: usize,
    versions: RangeInclusive<u32>,
    map: impl FnOnce(&Section<'_, '_>, u32) -> Result<T, E>,
) -> Result<T, E> {
    if text.len() > max_len {
        let kind = DocumentErrorKind::TooLarge {
            len: text.len(),
            max: max_len,
        };
        return Err(DocumentError::of_document(None, kind).into());
    }
    let document = DeTable::parse(text).map_err(|error| {
        let at = error.span().map(|span| TextLocation::of(text, span.start));
        let message = error.message().to_owned();
        DocumentError::of_document(at, DocumentErrorKind::Syntax { message })
    })?;
    let root = Section::root(document.get_ref(), text);
    // The version comes first: a newer document may use keys this schema does
    // not know, and the version is the actionable explanation.
    let version = check_version(&root, &versions)?;
    map(&root, version)
}

fn check_version(
    root: &Section<'_, '_>,
    versions: &RangeInclusive<u32>,
) -> Result<u32, DocumentError> {
    let version = root.required_integer(SCHEMA_VERSION_KEY)?;
    match u32::try_from(version.value) {
        Ok(found) if versions.contains(&found) => Ok(found),
        _ => Err(root.error(
            SCHEMA_VERSION_KEY,
            Some(version.span),
            DocumentErrorKind::UnsupportedSchemaVersion {
                found: version.value,
                supported: *versions.end(),
            },
        )),
    }
}
