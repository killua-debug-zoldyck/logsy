//! Sizes and spacing, in logical pixels. Windows scaling applies on top.

/// Text of the interface.
pub const INTERFACE_TEXT: f32 = 13.0;
/// Headings of panels.
pub const HEADING: f32 = 14.0;
/// Log text, until the user changes it.
pub const LOG_TEXT: f32 = 14.0;
/// Smallest size of log text (DESIGN.md).
pub const LOG_TEXT_MIN: f32 = 10.0;
/// Largest size of log text.
pub const LOG_TEXT_MAX: f32 = 24.0;
/// Line numbers.
pub const LINE_NUMBERS: f32 = 12.0;
/// Labels of a chart's axes (DESIGN.md: graph labels).
pub const GRAPH_LABELS: f32 = 12.0;

/// The step that all spacing is made of.
pub const SPACE: f32 = 4.0;
/// Radius of corners (DESIGN.md: 4 to 6).
pub const CORNER_RADIUS: u8 = 4;
/// Height of a button or field, and so of what can be clicked.
pub const CONTROL_HEIGHT: f32 = 24.0;
/// Space between two lines of log text, until the user changes it (the
/// line spacing of the Reader settings).
pub const LINE_GAP: f32 = 2.0;
/// Least line spacing: lines touch.
pub const LINE_GAP_MIN: f32 = 0.0;
/// Most line spacing (DESIGN.md).
pub const LINE_GAP_MAX: f32 = 12.0;
/// Digits that the column of line numbers has room for at least, so that it
/// rarely changes its width.
pub const MIN_LINE_DIGITS: u32 = 5;
/// Height of a row in a list.
pub const LIST_ROW: f32 = 20.0;
/// Height of the panel with a list when it first opens, and its least height:
/// its heading and a few rows.
pub const LIST_PANEL: f32 = 200.0;
/// The least height of that panel.
pub const LIST_PANEL_MIN: f32 = 90.0;
/// Most width of the names of files in a list.
pub const LIST_NAME: f32 = 220.0;
/// Width of the state of a file in a list.
pub const LIST_STATE: f32 = 150.0;
/// Most width of the welcome screen, and of its recent files.
pub const WELCOME_LIST: f32 = 640.0;
/// The most room above the welcome screen's column.
pub const WELCOME_TOP: f32 = 96.0;
/// A window at least this wide gives the things in a row their 8 apart;
/// a narrower one keeps 4, so that its rows do not wrap.
pub const ROOMY_WINDOW: f32 = 1024.0;
/// The room between things that belong together, across and down.
pub const GAP: f32 = 8.0;
/// The room between groups of things, and around a part.
pub const GROUP_GAP: f32 = 12.0;
/// The room between the things in a dialog, across and down.
pub const DIALOG_GAP: f32 = GAP;
/// The room around each part of a dialog: its header, body and footer.
pub const DIALOG_PAD: f32 = GROUP_GAP;
/// The title of a dialog: Semibold, well above the 13 of its fields.
pub const DIALOG_TITLE: f32 = 18.0;
/// A window at least this high gives dialogs their roomy padding; a
/// lower one keeps the room for the fields.
pub const ROOMY_DIALOG_WINDOW: f32 = 560.0;
/// The width of the keys in the Keyboard shortcuts dialog, so that the
/// descriptions of every menu start at the same place.
pub const KEYS_COLUMN: f32 = 130.0;
/// Size of a section heading in a dialog: 14 Semibold (DESIGN.md).
pub const SECTION_TITLE: f32 = 14.0;
/// Width of the dialog that lists every key, in two columns.
pub const KEYS_DIALOG: f32 = 900.0;
/// How strong the shadow under a dialog is, of the palette's shadow colour.
pub const WINDOW_SHADOW: f32 = 0.55;
/// How strong the shadow under a menu or tooltip is.
pub const POPUP_SHADOW: f32 = 0.45;
/// The `logsy.` wordmark on the welcome screen.
pub const WORDMARK: f32 = 32.0;
/// Least width of the buttons of the welcome screen, so that what is beside
/// them starts at the same place.
pub const WELCOME_BUTTON: f32 = 140.0;
/// Size of the sign of a bookmark beside a line number: as tall as a line
/// of the default log text, so that it is seen at a glance.
pub const BOOKMARK: [f32; 2] = [8.0, 14.0];
/// Width of the field for what is searched.
pub const SEARCH_FIELD: f32 = 300.0;
/// Width of the field for a path.
pub const PATH_FIELD: f32 = 360.0;
/// Width of the Browse… button beside a path field.
pub const BROWSE_BUTTON: f32 = 80.0;
/// Width of a dialog.
pub const DIALOG: f32 = 320.0;
/// Width of the dialog that opens a folder.
pub const FOLDER_DIALOG: f32 = 460.0;
/// Width of the dialog that exports evidence: room for a path field and its
/// button.
pub const EVIDENCE_DIALOG: f32 = 460.0;
/// Width of a field of a redaction rule.
pub const REDACTION_FIELD: f32 = 160.0;
/// Most height of the list of spans that a preview shows.
pub const PREVIEWED_SPANS: f32 = 160.0;
/// Width of the dialog in which the user says how each source is read.
pub const READING_DIALOG: f32 = 640.0;
/// Most height of the list of sources in that dialog.
pub const READING_SOURCES: f32 = 420.0;
/// Width of the profile, the time zone and the year of a source in it.
pub const ZONE_FIELD: f32 = 180.0;
/// Width of the sources sidebar when it first opens.
pub const SIDEBAR: f32 = 220.0;
/// The least width of the sources sidebar.
pub const SIDEBAR_MIN: f32 = 140.0;
/// The least width of a window in which the sidebar is drawn: in a
/// narrower one it collapses, so that the log keeps its room (#77).
pub const SIDEBAR_WINDOW: f32 = 720.0;
/// Width of the setup drawer beside the log.
pub const DRAWER: f32 = 440.0;
/// The least width of a window in which the drawer is beside the log; in a
/// narrower one it takes the whole width.
pub const DRAWER_WINDOW: f32 = 900.0;
/// The least height that the drawer keeps when it takes the place of the
/// log: its heading, a profile card and its buttons. The bars above scroll
/// in the rest (#77).
pub const DRAWER_LEAST: f32 = 220.0;
/// Width kept beside a profile card for its "Copy" button.
pub const CARD_ACTION: f32 = 60.0;
/// Rows of the live sample in the drawer.
pub const SAMPLE_ROWS: f32 = 4.0;
/// Width of the field for a side of the time filter.
pub const TIME_FIELD: f32 = 170.0;
/// Height of a dialog around what it scrolls: its buttons and margins, and
/// room around it.
pub const DIALOG_CHROME: f32 = 90.0;
/// Width of the dialog that edits highlight rules: a pattern and its
/// options on one line.
pub const HIGHLIGHT_DIALOG: f32 = 760.0;
/// Width of the list that chooses a highlight rule's style, which holds its
/// longest name, "Critical, double underline".
pub const STYLE_FIELD: f32 = 200.0;
/// Width of the parser preview.
pub const PREVIEW_DIALOG: f32 = 900.0;
/// Most height of what the preview shows.
pub const PREVIEW_HEIGHT: f32 = 640.0;
/// The shares of the preview below its heading that the totals and the marked
/// record have at most; the list has the rest.
pub const PREVIEW_TOTALS_SHARE: f32 = 0.3;
/// The share of the marked record.
pub const PREVIEW_RECORD_SHARE: f32 = 0.3;
/// The share of the timeline tab that its list keeps, at least.
pub const TIMELINE_LIST_SHARE: f32 = 0.6;
/// Rows that the list keeps also in a small window.
pub const TIMELINE_LIST_ROWS: f32 = 4.0;
/// Most height of the notes above the list.
pub const TIMELINE_NOTES: f32 = 100.0;
/// Most height of the boxes of the sources in the filters.
pub const TIMELINE_SOURCES: f32 = 60.0;
/// The share of a row of the answers to a moment that the name of the log has
/// at most.
pub const MOMENT_NAME_SHARE: f32 = 0.35;
/// Height of the notes above the answers to a moment.
pub const MOMENT_NOTES: f32 = 64.0;
/// Rows that the answers to a moment keep below their notes.
pub const MOMENT_LIST_ROWS: f32 = 2.0;
/// The share of a chart tab that the chart and its numbers keep, at least:
/// what is left is room for the form above, with Chart in view.
pub const CHART_SHARE: f32 = 0.55;
/// Height that the chart and its numbers keep also in a small window.
pub const CHART_MIN: f32 = 200.0;
/// The share of the chart's height that the numbers under it may take.
pub const CHART_BELOW_SHARE: f32 = 0.4;
/// Most height of the legend, the numbers and the pointer's line below a
/// chart; they scroll in it.
pub const CHART_BELOW: f32 = 100.0;
/// Height of the Events chart above the log as a strip, until the user
/// drags its splitter.
pub const EVENTS_STRIP: f32 = 200.0;
/// The share of the room above the log that the expanded Events chart takes,
/// until the user drags its splitter.
pub const EVENTS_EXPANDED_SHARE: f32 = 0.8;
/// The share of the expanded Events chart that its plot and what is under
/// it keep, at least; its options scroll in the rest.
pub const EVENTS_PLOT_SHARE: f32 = 0.5;
/// Least height of the plot of the Events chart; with less room the chart
/// area shows only its header.
pub const EVENTS_PLOT_MIN: f32 = 40.0;
/// Most height of the plot in the strip, which is as tall as what it holds.
pub const EVENTS_STRIP_PLOT: f32 = 72.0;
/// Height of the splitter under the Events chart.
pub const SPLITTER: f32 = 6.0;
/// Width of the labels of a chart's count axis.
pub const CHART_VALUE_AXIS: f32 = 64.0;
/// Height of the labels of a chart's time axis.
pub const CHART_TIME_AXIS: f32 = 20.0;
/// Least room for one label of the time axis.
pub const CHART_TIME_LABEL: f32 = 150.0;
/// Least room between two lines of the count axis.
pub const CHART_VALUE_STEP: f32 = 28.0;
/// Radius of a marker on a chart's line.
pub const CHART_MARKER: f32 = 3.5;
/// Width of a chart's line.
pub const CHART_LINE: f32 = 2.0;
/// Gap between the lines of a hatched bar.
pub const CHART_HATCH: f32 = 4.0;
/// Gap between the lines of a level's hatch and crosshatch, along the
/// block's width: wider than [`CHART_HATCH`], so that they are not read as
/// solid.
pub const CHART_PATTERN_STEP: f32 = 5.0;
/// Distance between the dots of a dotted block, both ways.
pub const CHART_DOT_STEP: f32 = 5.0;
/// Side of one dot of a dotted block: a square, which draws sharper and
/// cheaper than a circle this small.
pub const CHART_DOT: f32 = 2.0;
/// Width of a legend's sample.
pub const CHART_LEGEND_SAMPLE: f32 = 24.0;
/// The line pattern of each chart series, as DESIGN.md names them: lengths
/// drawn and left out in turn, from the start; none for a solid line.
pub const SERIES_DASHES: [&[f32]; 6] = [
    &[],
    &[8.0, 4.0],
    &[2.0, 3.0],
    &[8.0, 3.0, 2.0, 3.0],
    &[14.0, 5.0],
    &[8.0, 3.0, 2.0, 3.0, 2.0, 3.0],
];
/// Width of a scroll bar.
pub const SCROLL_BAR: f32 = 14.0;
/// Shortest handle of a scroll bar, so that it can be taken in any file.
pub const SCROLL_HANDLE_MIN: f32 = 24.0;
/// Width of a thin line: a separator, or the edge of a control below the
/// pointer.
pub const THIN_LINE: f32 = 1.0;
/// The space between the two thin lines of a double underline (a critical
/// highlight).
pub const HIGHLIGHT_DOUBLE_GAP: f32 = 2.0;
/// The distance between the dots of a dotted underline (notice), and their
/// radius. Dots, not dashes of one pixel, which a renderer can leave out.
pub const HIGHLIGHT_DOTS: [f32; 2] = [3.0, 0.75];
/// The length of each dash and gap of a dashed underline (positive).
pub const HIGHLIGHT_DASHES: [f32; 2] = [4.0, 3.0];
/// Width of the frame around the control with the keyboard focus. Thicker
/// than any other line, so that focus does not depend on its colour.
pub const FOCUS_LINE: f32 = 2.0;

/// Size of the window when it opens.
pub const WINDOW: [f32; 2] = [1200.0, 760.0];
/// Smallest size of the window that still holds its controls.
pub const MIN_WINDOW: [f32; 2] = [480.0, 320.0];
