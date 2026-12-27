use std::ops::Range;

use toml::de::{DeArray, DeTable, DeValue};

use crate::{DocumentError, DocumentErrorKind, KeyLocation, TextLocation};

/// A value read from a document and where it was written, as a byte range of
/// the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located<T> {
    /// The value.
    pub value: T,
    /// Its place in the text, for [`Section::locate`].
    pub span: Range<usize>,
}

/// Typed, located access to one TOML table of a document.
///
/// Every error names the key's dotted path and the place in the text, so the
/// author can find it.
#[derive(Clone, Debug)]
pub struct Section<'a, 'i> {
    table: &'a DeTable<'i>,
    path: String,
    span: Option<Range<usize>>,
    text: &'a str,
}

impl<'a, 'i> Section<'a, 'i> {
    /// The document's top-level table.
    pub(crate) fn root(table: &'a DeTable<'i>, text: &'a str) -> Self {
        Self {
            table,
            path: String::new(),
            span: None,
            text,
        }
    }

    /// Rejects the first key not in `allowed`.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentErrorKind::UnknownKey`], naming the allowed keys.
    pub fn reject_unknown_keys(&self, allowed: &[&str]) -> Result<(), DocumentError> {
        let unknown = self
            .table
            .iter()
            .find(|(key, _)| !allowed.contains(&key.get_ref().as_ref()));
        match unknown {
            Some((key, _)) => Err(self.error(
                key.get_ref(),
                Some(key.span()),
                DocumentErrorKind::UnknownKey {
                    allowed: allowed.join(", "),
                },
            )),
            None => Ok(()),
        }
    }

    /// Where this table is, for an error about the table as a whole.
    pub fn location(&self) -> KeyLocation {
        KeyLocation {
            key: self.path.clone(),
            at: self
                .span
                .clone()
                .map(|span| TextLocation::of(self.text, span.start)),
        }
    }

    /// Where `key` of this table is, for an error about it: at `span` or,
    /// without one, at the table itself.
    pub fn locate(&self, key: &str, span: Option<Range<usize>>) -> KeyLocation {
        KeyLocation {
            key: self.key_path(key),
            at: span
                .or_else(|| self.span.clone())
                .map(|span| TextLocation::of(self.text, span.start)),
        }
    }

    pub(crate) fn error(
        &self,
        key: &str,
        span: Option<Range<usize>>,
        kind: DocumentErrorKind,
    ) -> DocumentError {
        DocumentError {
            location: self.locate(key, span),
            kind,
        }
    }

    fn key_path(&self, key: &str) -> String {
        if self.path.is_empty() {
            key.to_owned()
        } else {
            format!("{}.{key}", self.path)
        }
    }

    /// Where the value of `key` is in the text, if the key is present.
    pub fn value_span(&self, key: &str) -> Option<Range<usize>> {
        self.value(key).map(|(_, span)| span)
    }

    fn value(&self, key: &str) -> Option<(&'a DeValue<'i>, Range<usize>)> {
        self.table
            .iter()
            .find(|(name, _)| name.get_ref() == key)
            .map(|(_, value)| (value.get_ref(), value.span()))
    }

    fn wrong_type(
        &self,
        key: &str,
        expected: &'static str,
        value: &DeValue<'_>,
        span: Range<usize>,
    ) -> DocumentError {
        self.error(
            key,
            Some(span),
            DocumentErrorKind::WrongType {
                expected,
                found: value.type_str(),
            },
        )
    }

    fn missing(&self, key: &str) -> DocumentError {
        self.error(key, None, DocumentErrorKind::MissingKey)
    }

    /// The string at `key`, if present.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentErrorKind::WrongType`] for another type.
    pub fn string(&self, key: &str) -> Result<Option<Located<&'a str>>, DocumentError> {
        match self.value(key) {
            None => Ok(None),
            Some((DeValue::String(text), span)) => Ok(Some(Located {
                value: text.as_ref(),
                span,
            })),
            Some((other, span)) => Err(self.wrong_type(key, "string", other, span)),
        }
    }

    /// The string at `key`.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentErrorKind::MissingKey`] if there is none and
    /// [`DocumentErrorKind::WrongType`] for another type.
    pub fn required_string(&self, key: &str) -> Result<Located<&'a str>, DocumentError> {
        self.string(key)?.ok_or_else(|| self.missing(key))
    }

    /// The boolean at `key`, if present.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentErrorKind::WrongType`] for another type.
    pub fn boolean(&self, key: &str) -> Result<Option<Located<bool>>, DocumentError> {
        match self.value(key) {
            None => Ok(None),
            Some((DeValue::Boolean(value), span)) => Ok(Some(Located {
                value: *value,
                span,
            })),
            Some((other, span)) => Err(self.wrong_type(key, "boolean", other, span)),
        }
    }

    /// The integer at `key`, if present.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentErrorKind::WrongType`] for another type and
    /// [`DocumentErrorKind::IntegerOverflow`] if it does not fit in 64 bits.
    pub fn integer(&self, key: &str) -> Result<Option<Located<i64>>, DocumentError> {
        match self.value(key) {
            None => Ok(None),
            Some((DeValue::Integer(integer), span)) => {
                match i64::from_str_radix(integer.as_str(), integer.radix()) {
                    Ok(value) => Ok(Some(Located { value, span })),
                    Err(_) => Err(self.error(key, Some(span), DocumentErrorKind::IntegerOverflow)),
                }
            }
            Some((other, span)) => Err(self.wrong_type(key, "integer", other, span)),
        }
    }

    /// The integer at `key`.
    ///
    /// # Errors
    ///
    /// As for [`integer`](Self::integer), and
    /// [`DocumentErrorKind::MissingKey`] if there is none.
    pub fn required_integer(&self, key: &str) -> Result<Located<i64>, DocumentError> {
        self.integer(key)?.ok_or_else(|| self.missing(key))
    }

    /// The float at `key`. An integer is another type: a document says which
    /// one it means.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentErrorKind::MissingKey`] if there is none and
    /// [`DocumentErrorKind::WrongType`] for another type.
    pub fn required_float(&self, key: &str) -> Result<Located<f64>, DocumentError> {
        let (value, span) = self.value(key).ok_or_else(|| self.missing(key))?;
        self.as_float(key, value, span)
    }

    /// The array of floats at `key`, each located.
    ///
    /// # Errors
    ///
    /// As for [`required_float`](Self::required_float), naming the element.
    pub fn required_floats(&self, key: &str) -> Result<Located<Vec<Located<f64>>>, DocumentError> {
        let (value, span) = self.value(key).ok_or_else(|| self.missing(key))?;
        let DeValue::Array(array) = value else {
            return Err(self.wrong_type(key, "array of floats", value, span));
        };
        let floats = array.iter().enumerate().map(|(index, item)| {
            self.as_float(&format!("{key}[{index}]"), item.get_ref(), item.span())
        });
        Ok(Located {
            value: floats.collect::<Result<_, _>>()?,
            span,
        })
    }

    fn as_float(
        &self,
        key: &str,
        value: &DeValue<'_>,
        span: Range<usize>,
    ) -> Result<Located<f64>, DocumentError> {
        // The TOML parser only yields floats that Rust can read.
        match value {
            DeValue::Float(float) => match float.as_str().parse() {
                Ok(value) => Ok(Located { value, span }),
                Err(_) => Err(self.wrong_type(key, "float", value, span)),
            },
            _ => Err(self.wrong_type(key, "float", value, span)),
        }
    }

    /// The table at `key`, if present.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentErrorKind::WrongType`] for another type.
    pub fn table(&self, key: &str) -> Result<Option<Section<'a, 'i>>, DocumentError> {
        match self.value(key) {
            None => Ok(None),
            Some((DeValue::Table(table), span)) => {
                Ok(Some(self.child(table, self.key_path(key), span)))
            }
            Some((other, span)) => Err(self.wrong_type(key, "table", other, span)),
        }
    }

    /// The table at `key`.
    ///
    /// # Errors
    ///
    /// As for [`table`](Self::table), and [`DocumentErrorKind::MissingKey`]
    /// if there is none.
    pub fn required_table(&self, key: &str) -> Result<Section<'a, 'i>, DocumentError> {
        self.table(key)?.ok_or_else(|| self.missing(key))
    }

    /// The array of tables at `key` (`[[key]]`), empty if absent, and the
    /// array's place in the text.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentErrorKind::WrongType`] for another type.
    pub fn tables(
        &self,
        key: &str,
    ) -> Result<(Vec<Section<'a, 'i>>, Option<Range<usize>>), DocumentError> {
        let Some((value, span)) = self.value(key) else {
            return Ok((Vec::new(), None));
        };
        let DeValue::Array(array) = value else {
            return Err(self.wrong_type(key, "array of tables", value, span));
        };
        let sections = self.array_tables(key, array)?;
        Ok((sections, Some(span)))
    }

    fn array_tables(
        &self,
        key: &str,
        array: &'a DeArray<'i>,
    ) -> Result<Vec<Section<'a, 'i>>, DocumentError> {
        array
            .iter()
            .enumerate()
            .map(|(index, item)| match item.get_ref() {
                DeValue::Table(table) => Ok(self.child(
                    table,
                    format!("{}[{index}]", self.key_path(key)),
                    item.span(),
                )),
                other => Err(self.wrong_type(key, "array of tables", other, item.span())),
            })
            .collect()
    }

    fn child(&self, table: &'a DeTable<'i>, path: String, span: Range<usize>) -> Section<'a, 'i> {
        Section {
            table,
            path,
            span: Some(span),
            text: self.text,
        }
    }
}
