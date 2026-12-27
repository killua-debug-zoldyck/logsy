use crate::FormatError;

/// One component of a timestamp that a format directive reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Directive {
    /// `%Y`: four-digit year.
    Year,
    /// `%m`: two-digit month.
    Month,
    /// `%b`: English month abbreviation, any case.
    MonthName,
    /// `%d`: two-digit day.
    Day,
    /// `%e`: day of one or two digits, possibly after a padding space.
    DayPadded,
    /// `%H`: two-digit hour, 00 to 23.
    Hour,
    /// `%M`: two-digit minute.
    Minute,
    /// `%S`: two-digit second.
    Second,
    /// `%f`: one to nine digits of a fraction of a second.
    Fraction,
    /// `%z`: UTC offset, `Z`, `+hh:mm`, `+hhmm` or `+hh`.
    Offset,
    /// `%s`: Unix seconds.
    Epoch,
}

impl Directive {
    fn from_char(directive: char) -> Option<Self> {
        Some(match directive {
            'Y' => Self::Year,
            'm' => Self::Month,
            'b' => Self::MonthName,
            'd' => Self::Day,
            'e' => Self::DayPadded,
            'H' => Self::Hour,
            'M' => Self::Minute,
            'S' => Self::Second,
            'f' => Self::Fraction,
            'z' => Self::Offset,
            's' => Self::Epoch,
            _ => return None,
        })
    }

    /// Which timestamp component the directive fills: directives with the
    /// same component (`%m` and `%b`, `%d` and `%e`) cannot both appear.
    fn component(self) -> usize {
        match self {
            Self::Year => 0,
            Self::Month | Self::MonthName => 1,
            Self::Day | Self::DayPadded => 2,
            Self::Hour => 3,
            Self::Minute => 4,
            Self::Second => 5,
            Self::Fraction => 6,
            Self::Offset => 7,
            Self::Epoch => 8,
        }
    }
}

const COMPONENTS: usize = 9;

/// One step of a parsed format: a character to match exactly or a
/// directive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FormatItem {
    Literal(char),
    Field(Directive),
}

/// A validated timestamp format in a `strftime`-like language: directives
/// such as `%Y` read a component, `%%` is a percent sign and every other
/// character must appear exactly.
///
/// A format either reads Unix seconds (`%s`, optionally with `%f`), or reads
/// a calendar time with at least month, day, hour and minute. The year is
/// optional: formats such as syslog's `%b %e %H:%M:%S` have none, and the
/// year is then inferred when timestamps are normalized. Numeric directives
/// have fixed widths (except `%e`, `%f` and `%s`), so formats without
/// separators such as `%Y%m%d%H%M%S` work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimestampFormat {
    text: String,
    items: Vec<FormatItem>,
}

impl TimestampFormat {
    /// Parses and validates `format`.
    ///
    /// # Errors
    ///
    /// Returns the [`FormatError`] that explains what is wrong.
    pub fn parse(format: &str) -> Result<Self, FormatError> {
        if format.is_empty() {
            return Err(FormatError::Empty);
        }
        let mut items = Vec::new();
        let mut seen = [false; COMPONENTS];
        let mut chars = format.chars();
        while let Some(character) = chars.next() {
            if character != '%' {
                items.push(FormatItem::Literal(character));
                continue;
            }
            let directive_char = chars.next().ok_or(FormatError::DanglingPercent)?;
            if directive_char == '%' {
                items.push(FormatItem::Literal('%'));
                continue;
            }
            let directive =
                Directive::from_char(directive_char).ok_or(FormatError::UnknownDirective {
                    directive: directive_char,
                })?;
            let component = directive.component();
            if seen[component] {
                return Err(FormatError::RepeatedDirective {
                    directive: directive_char,
                });
            }
            seen[component] = true;
            items.push(FormatItem::Field(directive));
        }
        check_components(&seen)?;
        Ok(Self {
            text: format.to_owned(),
            items,
        })
    }

    /// The format as written.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Whether timestamps in this format carry their year (`%Y`, or `%s`,
    /// which is a complete instant).
    pub fn has_year(&self) -> bool {
        self.items
            .iter()
            .any(|item| matches!(item, FormatItem::Field(Directive::Year | Directive::Epoch)))
    }

    /// Whether timestamps in this format carry their offset from UTC (`%z`,
    /// or `%s`, which is a complete instant), so that they need no time zone.
    pub fn has_offset(&self) -> bool {
        self.items.iter().any(|item| {
            matches!(
                item,
                FormatItem::Field(Directive::Offset | Directive::Epoch)
            )
        })
    }

    /// The parsed steps, in order.
    pub(crate) fn items(&self) -> &[FormatItem] {
        &self.items
    }
}

fn check_components(seen: &[bool; COMPONENTS]) -> Result<(), FormatError> {
    let has = |directive: Directive| seen[directive.component()];
    if has(Directive::Epoch) {
        let calendar = [
            Directive::Year,
            Directive::Month,
            Directive::Day,
            Directive::Hour,
            Directive::Minute,
            Directive::Second,
            Directive::Offset,
        ];
        if calendar.into_iter().any(has) {
            return Err(FormatError::EpochWithCalendar);
        }
        return Ok(());
    }
    let required = [
        (Directive::Month, "month (%m or %b)"),
        (Directive::Day, "day (%d or %e)"),
        (Directive::Hour, "hour (%H)"),
        (Directive::Minute, "minute (%M)"),
    ];
    if let Some((_, component)) = required.into_iter().find(|(directive, _)| !has(*directive)) {
        return Err(FormatError::MissingComponent { component });
    }
    if has(Directive::Fraction) && !has(Directive::Second) {
        return Err(FormatError::FractionWithoutSeconds);
    }
    Ok(())
}
