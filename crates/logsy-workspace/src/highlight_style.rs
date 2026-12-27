/// How a highlight rule makes text stand out: one of a fixed set of semantic
/// names. The design system maps each to a colour; no rule holds one.
///
/// The first three are ordered by urgency. Colour is never the only sign:
/// each style also has its own [`cue`](Self::cue) and a
/// [`label`](Self::label) for assistive technology (DESIGN.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HighlightStyle {
    /// Needs attention now.
    Critical,
    /// Should be looked at.
    Important,
    /// Worth noticing.
    Notice,
    /// Something went well.
    Positive,
    /// Expected noise, to be read past.
    Muted,
}

/// What a highlight style shows besides its colour, so that it can be told
/// apart without seeing colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HighlightCue {
    /// Two lines under the text.
    DoubleUnderline,
    /// One line under the text.
    SolidUnderline,
    /// A dotted line under the text.
    DottedUnderline,
    /// A dashed line under the text.
    DashedUnderline,
    /// Slanted text.
    Italic,
}

impl HighlightStyle {
    /// Every style, in the order a list offers them.
    pub const ALL: [Self; 5] = [
        Self::Critical,
        Self::Important,
        Self::Notice,
        Self::Positive,
        Self::Muted,
    ];

    /// The style's name in saved rules. Names never change.
    pub fn name(self) -> &'static str {
        match self {
            Self::Critical => "critical",
            Self::Important => "important",
            Self::Notice => "notice",
            Self::Positive => "positive",
            Self::Muted => "muted",
        }
    }

    /// The style named `name`.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|style| style.name() == name)
    }

    /// The name shown to the user and read out by a screen reader.
    pub fn label(self) -> &'static str {
        match self {
            Self::Critical => "Critical",
            Self::Important => "Important",
            Self::Notice => "Notice",
            Self::Positive => "Positive",
            Self::Muted => "Muted",
        }
    }

    /// The sign other than colour.
    pub fn cue(self) -> HighlightCue {
        match self {
            Self::Critical => HighlightCue::DoubleUnderline,
            Self::Important => HighlightCue::SolidUnderline,
            Self::Notice => HighlightCue::DottedUnderline,
            Self::Positive => HighlightCue::DashedUnderline,
            Self::Muted => HighlightCue::Italic,
        }
    }
}
