//! Which part of the profile form the key of an error names, so that the
//! editor shows the error at that field.

/// A part of the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FormPart {
    /// `name`.
    Name,
    /// `timestamp.pattern`, or the `[timestamp]` section as a whole.
    TimePattern,
    /// `timestamp.format`.
    TimeFormat,
    /// `timestamp.timezone`.
    TimeZone,
    /// `severity.pattern`, or the section.
    LevelPattern,
    /// A part of the field at this index, zero-based as the key is.
    Field(usize, FieldPart),
    /// `multiline.strategy`, or the section.
    Grouping,
    /// The text as a whole, or a key the form has no field for.
    Whole,
}

/// A part of one field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FieldPart {
    /// `name`, or the field as a whole.
    Name,
    /// `pattern`.
    Pattern,
    /// `type`.
    Type,
    /// `unit`.
    Unit,
}

impl FormPart {
    /// The part that `key`, a dotted path such as `fields[2].pattern`,
    /// names.
    pub(crate) fn of_key(key: &str) -> Self {
        let (head, rest) = key.split_once('.').unwrap_or((key, ""));
        match (head, rest) {
            ("name", "") => Self::Name,
            ("timestamp", "format") => Self::TimeFormat,
            ("timestamp", "timezone") => Self::TimeZone,
            ("timestamp", _) => Self::TimePattern,
            ("severity", _) => Self::LevelPattern,
            ("multiline", _) => Self::Grouping,
            (field, rest) => {
                let index = field
                    .strip_prefix("fields[")
                    .and_then(|inside| inside.strip_suffix(']'))
                    .and_then(|index| index.parse().ok());
                let part = match rest {
                    "pattern" => FieldPart::Pattern,
                    "type" => FieldPart::Type,
                    "unit" => FieldPart::Unit,
                    _ => FieldPart::Name,
                };
                index.map_or(Self::Whole, |index| Self::Field(index, part))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_key_the_engine_reports_names_its_field() {
        for (key, part) in [
            ("name", FormPart::Name),
            ("timestamp", FormPart::TimePattern),
            ("timestamp.pattern", FormPart::TimePattern),
            ("timestamp.format", FormPart::TimeFormat),
            ("timestamp.timezone", FormPart::TimeZone),
            ("severity.pattern", FormPart::LevelPattern),
            ("fields[2].pattern", FormPart::Field(2, FieldPart::Pattern)),
            ("fields[0].name", FormPart::Field(0, FieldPart::Name)),
            ("fields[10].type", FormPart::Field(10, FieldPart::Type)),
            ("fields[1].unit", FormPart::Field(1, FieldPart::Unit)),
            ("fields[1]", FormPart::Field(1, FieldPart::Name)),
            ("multiline.strategy", FormPart::Grouping),
            ("fields", FormPart::Whole),
            ("fields[x].name", FormPart::Whole),
            ("schema_version", FormPart::Whole),
            ("", FormPart::Whole),
        ] {
            assert_eq!(FormPart::of_key(key), part, "{key}");
        }
    }
}
