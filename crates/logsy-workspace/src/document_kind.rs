/// What a saved document is, which decides the format of its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DocumentKind {
    /// A reusable search.
    SearchProfile,
    /// A metric definition with its aggregation settings.
    ChartConfiguration,
    /// A parser profile, in `logsy-parser`'s format.
    ParserProfile,
    /// Highlight rules.
    HighlightRules,
}

impl DocumentKind {
    /// The kind as stored in the workspace. Stored values never change.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::SearchProfile => "search_profile",
            Self::ChartConfiguration => "chart_configuration",
            Self::ParserProfile => "parser_profile",
            Self::HighlightRules => "highlight_rules",
        }
    }
}
