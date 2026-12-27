use std::error::Error;
use std::fmt;

/// The directives a timestamp format may use, for error messages.
const SUPPORTED: &str = "%Y year, %m month, %b month name (Jan), %d day, %e day (1 or 2 \
                         digits, space-padded), %H hour (00-23), %M minute, %S second, %f \
                         fraction of a second, %z UTC offset (Z, +01:00, +0100 or +01), %s Unix \
                         seconds and %% for a percent sign";

/// A timestamp format that cannot be used. Each message says how to fix it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormatError {
    /// The format is empty.
    Empty,
    /// `%` is followed by a character that is not a directive.
    UnknownDirective {
        /// The character after `%`.
        directive: char,
    },
    /// The format ends with a lone `%`.
    DanglingPercent,
    /// A component appears twice, for example `%Y` twice or both `%m` and
    /// `%b`.
    RepeatedDirective {
        /// The directive that repeats a component.
        directive: char,
    },
    /// A calendar format lacks a component every timestamp needs.
    MissingComponent {
        /// The missing component and its directives.
        component: &'static str,
    },
    /// `%f` is used without `%S`.
    FractionWithoutSeconds,
    /// `%s` is combined with calendar directives or an offset; Unix seconds
    /// are a complete UTC instant on their own.
    EpochWithCalendar,
}

impl fmt::Display for FormatError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(
                formatter,
                "the timestamp format is empty: describe the timestamp with {SUPPORTED}"
            ),
            Self::UnknownDirective { directive } => write!(
                formatter,
                "%{directive} is not a timestamp directive; use {SUPPORTED}"
            ),
            Self::DanglingPercent => formatter
                .write_str("the timestamp format ends with a lone %: write %% for a percent sign"),
            Self::RepeatedDirective { directive } => write!(
                formatter,
                "%{directive} repeats a component already in the format: give each of year, \
                 month, day, hour, minute, second, fraction and offset at most once"
            ),
            Self::MissingComponent { component } => write!(
                formatter,
                "the timestamp format has no {component}: a timestamp needs month, day, hour \
                 and minute (or %s for Unix seconds)"
            ),
            Self::FractionWithoutSeconds => {
                formatter.write_str("%f (fraction of a second) needs %S (second) as well")
            }
            Self::EpochWithCalendar => formatter.write_str(
                "%s (Unix seconds) is a complete UTC time: combine it only with %f, not with \
                 calendar directives or %z",
            ),
        }
    }
}

impl Error for FormatError {}
