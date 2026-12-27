/// How serious an event is, from least to most severe.
///
/// Log formats spell levels many ways; [`from_text`](Self::from_text) maps
/// the common spellings to these six levels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// Finest-grained diagnostics.
    Trace,
    /// Diagnostics for developers.
    Debug,
    /// Normal operation, including notices.
    Info,
    /// Something unexpected that did not stop the operation.
    Warning,
    /// An operation failed.
    Error,
    /// The application or a component cannot continue: fatal, critical,
    /// alert and emergency levels.
    Critical,
}

/// Spellings of each level, matched ignoring ASCII case. They cover log4j,
/// .NET and Serilog (abbreviations), syslog keywords, Java logging
/// (`SEVERE`, `FINE`) and single-letter Android levels.
const SPELLINGS: [(&str, Severity); 34] = [
    ("trace", Severity::Trace),
    ("trc", Severity::Trace),
    ("verbose", Severity::Trace),
    ("vrb", Severity::Trace),
    ("finest", Severity::Trace),
    ("finer", Severity::Trace),
    ("v", Severity::Trace),
    ("debug", Severity::Debug),
    ("dbg", Severity::Debug),
    ("fine", Severity::Debug),
    ("d", Severity::Debug),
    ("info", Severity::Info),
    ("inf", Severity::Info),
    ("information", Severity::Info),
    ("notice", Severity::Info),
    ("i", Severity::Info),
    ("warn", Severity::Warning),
    ("warning", Severity::Warning),
    ("wrn", Severity::Warning),
    ("w", Severity::Warning),
    ("error", Severity::Error),
    ("err", Severity::Error),
    ("severe", Severity::Error),
    ("e", Severity::Error),
    ("fatal", Severity::Critical),
    ("ftl", Severity::Critical),
    ("critical", Severity::Critical),
    ("crit", Severity::Critical),
    ("alert", Severity::Critical),
    ("emerg", Severity::Critical),
    ("emergency", Severity::Critical),
    ("panic", Severity::Critical),
    ("f", Severity::Critical),
    ("a", Severity::Critical),
];

impl Severity {
    /// Every level, from least to most severe.
    pub const ALL: [Self; 6] = [
        Self::Trace,
        Self::Debug,
        Self::Info,
        Self::Warning,
        Self::Error,
        Self::Critical,
    ];

    /// The level a log spells as `text`, such as `WRN` or `Warning`, or
    /// `None` for a spelling Logsy does not know.
    pub fn from_text(text: &str) -> Option<Self> {
        SPELLINGS
            .iter()
            .find(|(spelling, _)| spelling.eq_ignore_ascii_case(text))
            .map(|(_, level)| *level)
    }

    /// The level's lowercase name, such as `warning`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Critical => "critical",
        }
    }
}
