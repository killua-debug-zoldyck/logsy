use eframe::egui::Color32;
use logsy_platform::SystemColour;

/// The colours of the window. A value, so that the palette of a Windows
/// contrast theme ([`Palette::for_system`]) can replace [`NEUTRAL_VIOLET`] as a
/// whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// The canvas behind log text.
    pub background: Color32,
    /// Navigation.
    pub sidebar: Color32,
    /// Panels, bars and dialogs.
    pub surface: Color32,
    /// Interactive surfaces.
    pub hover: Color32,
    /// Subtle separators. Decoration only: its contrast is too low to mark
    /// the edge of a control.
    pub border: Color32,
    /// The line below the active tab, focus and primary controls.
    pub accent: Color32,
    /// Behind selected text and controls that are switched on. Text keeps its
    /// own colour on it.
    pub selection: Color32,
    /// Main content.
    pub primary_text: Color32,
    /// Metadata.
    pub secondary_text: Color32,
    /// Line numbers and secondary details.
    pub muted_text: Color32,
    /// The level word of normal events.
    pub information: Color32,
    /// The level word of warnings.
    pub warning: Color32,
    /// The level word of errors and worse.
    pub error: Color32,
    /// Behind text that was searched for. Only primary text is readable on it,
    /// or [`text_on_selection`](Self::text_on_selection) if there is one.
    pub search_match: Color32,
    /// The colour of all text on [`selection`](Self::selection) and
    /// [`search_match`](Self::search_match), or `None` where text keeps its
    /// own colour there.
    pub text_on_selection: Option<Color32>,
    /// Behind text that a highlight rule marks.
    pub highlight: HighlightTints,
    /// The edge of a control that is idle, or `None` where its fill alone
    /// sets it apart.
    pub control_edge: Option<Color32>,
    /// The shadow under dialogs, menus and tooltips, and the dimming behind
    /// a dialog that must be answered first (owner decision D1); `None`
    /// where only the theme's colours may be drawn.
    pub shadow: Option<Color32>,
    /// The series of a chart, in order. Each goes with its own marker and
    /// line pattern, so that none is told by colour alone (DESIGN.md).
    pub series: [Color32; 6],
}

/// What is behind text that a highlight rule marks, by its style (ADR 0020).
/// Only primary text is readable on a tint. Each style also has its own
/// underline, so that none is told by colour alone.
/// The `muted` style has no tint: its text is secondary text in italic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighlightTints {
    /// Needs attention now; double underline.
    pub critical: Color32,
    /// Should be looked at; underline.
    pub important: Color32,
    /// Worth noticing; dotted underline.
    pub notice: Color32,
    /// Something went well; dashed underline.
    pub positive: Color32,
}

/// The Neutral violet theme, the only designed one.
pub const NEUTRAL_VIOLET: Palette = Palette {
    background: Color32::from_rgb(0x0E, 0x0E, 0x0F),
    sidebar: Color32::from_rgb(0x19, 0x19, 0x1B),
    surface: Color32::from_rgb(0x21, 0x21, 0x24),
    hover: Color32::from_rgb(0x2A, 0x2A, 0x2E),
    border: Color32::from_rgb(0x43, 0x43, 0x48),
    accent: Color32::from_rgb(0xB0, 0x9C, 0xFF),
    selection: Color32::from_rgb(0x3A, 0x31, 0x60),
    primary_text: Color32::from_rgb(0xE6, 0xE6, 0xE6),
    secondary_text: Color32::from_rgb(0xA6, 0xA6, 0xA8),
    muted_text: Color32::from_rgb(0x92, 0x92, 0x92),
    information: Color32::from_rgb(0x8D, 0xB7, 0xE6),
    warning: Color32::from_rgb(0xE6, 0xBC, 0x58),
    error: Color32::from_rgb(0xFF, 0x7D, 0x76),
    search_match: Color32::from_rgb(0x66, 0x52, 0x00),
    text_on_selection: None,
    highlight: HighlightTints {
        critical: Color32::from_rgb(0x98, 0x27, 0x3C),
        important: Color32::from_rgb(0x70, 0x2A, 0x00),
        notice: Color32::from_rgb(0x37, 0x55, 0x6C),
        positive: Color32::from_rgb(0x0C, 0x52, 0x29),
    },
    control_edge: None,
    shadow: Some(Color32::BLACK),
    series: [
        Color32::from_rgb(0x4B, 0xFF, 0xD2),
        Color32::from_rgb(0xE1, 0x1E, 0x78),
        Color32::from_rgb(0xFF, 0xFF, 0x5A),
        Color32::from_rgb(0x1E, 0x78, 0xB4),
        Color32::from_rgb(0xB4, 0x78, 0x00),
        Color32::from_rgb(0xA5, 0x00, 0xFF),
    ],
};

/// A colour that Windows gives, for the palette of a contrast theme.
pub(super) fn rgb(colour: SystemColour) -> Color32 {
    Color32::from_rgb(colour.red, colour.green, colour.blue)
}
