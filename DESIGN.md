# Logsy — Design System

The repository's visual specification. Centralize design tokens and typography in the desktop UI rather than duplicating hardcoded styles. Every contribution follows this design system and must not add light mode; Windows High Contrast support is the only alternate palette. Validate visual changes using representative synthetic log data and search, timeline and analytics views.

## Layout

A modern, dense but readable interface optimized for investigation, with the dark-only Neutral violet theme and keyboard-first operations.

Built (UI redesign, phases 1 to 8): a menu bar at the top holds every command with its keys, open or not; a command that cannot run is dimmed and says why. F10 goes to it from the keyboard. Help ▸ User guide… (F1) opens the user guide, HTML pages beside `logsy.exe`, in the default browser; the guide uses the same Neutral violet tokens in `docs/user-guide/guide.css`. Below it, one row holds the workspace, the tabs and, for the log that is shown, Follow, Highlights and Reader settings. Notices and what happened to the shown file follow above the log. Analysis sits above the log, not instead of it: View ▸ Events chart or Ctrl + E shows the Events chart there, off until asked, as a strip (its header, the plot and a bar with Go to, List these events and Show this time in the timeline for the chosen buckets) that Expand grows into the full chart with its options, Range… and Export… under its toolbar, the legend under it and the numbers of the chosen buckets in a row under the legend, so that the plot takes the whole width; it counts in at most 90 buckets (the Metrics chart 240), so that a bar is about 12 px wide in a window 1,440 wide and its fill pattern reads instead of shimmering; the strip is as tall as what it holds, so that the log has the rest; a splitter under it, dragged or moved with Up and Down, sets its height for the session, and Hide hides it. The timeline and the Metrics chart stay tabs (phase 7); the Events strip is not shown on the Metrics tab, which is a chart of its own. The Metrics tab says in one line what a metric is, then its metrics are one table under the names of its columns (Name, Read from, Field or pattern, Type, Unit), which stay when something is typed, with a ✕ at the end of each row; Sources and Time follow as a form, then Chart; the chart keeps 55 % of the tab, 200 px at least, and the form has the rest, so that Chart is in view in a window of usual size, and the chart and its numbers line up with the form, 8 px in. The timeline's rows are one table under the names of its columns, Time (UTC), Source, Level and Event, in Secondary text over a thin line; every time is written to the millisecond at least, and to every digit it has, so that the column lines up, and a column only widens. Above it, the text filter comes first with Match case, Regex, Apply filters and Clear filters; the sources, levels and times wait behind one line that says what they keep (All sources · all levels · any time) with Change…, which shows them as a form of Sources, Levels and Time. Below the log are the search bar, always there while a log is shown, then the results panel, then the status bar. Things in a row are 8 px apart in a window at least 1024 px wide and 4 in a narrower one, so that its rows do not wrap; rows of controls are 4 apart, dialogs 8. Menu titles have the same gap inside their buttons plus 4 between them, 20 px between the words in a wide window. A framed dialog's header and body are one surface with no line between them, 12 apart; its footer band has 8 above and below the buttons. A dialog shows first the one thing most people come to it for: its fields are a form of two columns (`ui/form.rs`), short labels on the left and the controls on the right from one edge to the body's right edge, rows 8 apart, each label at the top of its row beside the first control; options that are rarely changed wait behind one row that says their values in words, with Change… (Open folder: Which files). A choice from a list is one control that opens it (Reader settings: Font); Reader settings ends with a sample, two lines of log text as the log draws them, on the log's background. The field comes before a choice that says how to read it (Go to: the number, then Line or Byte offset under it). A list of like things gives each one line (Highlight rules: a rule's number, its text, which takes the rest of the line, the search bar's switches, its style with a sample, then its up and down chevrons and ✕), so that the lines end at the body's right edge, 8 apart. Things with the same columns are one table (How sources are read: each source's name, its profile, then its state with Use and Setup…, which wrap in a narrow window), and a dialog's buttons are always in its footer. The search bar holds four groups, 12 px apart and 8 within: the field with its ✕ and the switches as signs (Aa, ab|, .\*), Search or Stop in one slot as wide as the wider of them, Previous match and Next match as drawn up and down chevrons, and the count; every sign is named for screen readers and in a tooltip with its key, and the notes are under the bar. With no search, Matches lists Enter, F3 and Shift + F3 with what each does. A bookmark is a ribbon in a lane of its own left of the line number, as tall as a line of the default log text; the Bookmarks tab counts them in the file by its name when they are all in one. The results panel holds the lists as tabs: Matches, Bookmarks and Chart records always, Recent files, Skipped files and Same moment while asked for, with a cross. With nothing in any tab it is only its row of tabs. The commands come from one table (`ui/commands.rs`), which the menus, the shortcuts and the user guide's table of every key share. On the left of the log, the sources sidebar lists each open file with its size, its lines or how far it is indexed, and one label, with a shape of its own, that says how it is read (Set up, Needs a time zone, Text only, the profile's name, or why it cannot be read). It is open whenever a file is open, View ▸ Sources sidebar or Ctrl + Shift + E closes it for the session, and it is resizable. A source opens its setup drawer on the right of the log: profile cards, each with Copy beside it, the time zone and year when needed, a live sample, and Apply; Load a profile file… and, when no built-in reads the file, Make a profile for this file… above the cards (phase 6). The profile editor takes the place of the log in any window: its heading and the form or the text, the sample and the table of fields scroll; Save as…, Save and apply and Cancel stay below them. With no file open, the window is a welcome screen: the ways in (Open file…, Open folder…, Open workspace…, each with its keys, and dropping anywhere on the window, which names what will open while files are dragged over it), what to try next with its keys, Keyboard shortcuts, and the recent files at the bottom, shown without being looked at; its guide scrolls in a small window and the recent files keep their room. Open folder, Go to, Reader settings, Highlight rules, How sources are read, Keyboard shortcuts (every menu's keys under its name in 14 Semibold, in two columns, so that all are seen at once in a window 1,440 by 900), Export evidence (Content first, then the rules of a redacted export, then the folder, with Export and Close in the footer), Save as new workspace and Open workspace (which ask for the file in a dialog, so nothing above the log moves), the workspace path review, and the unsaved-notes question share one dialog frame (`ui/dialog.rs`), as do Open a file or folder, Keyboard shortcuts and the Parser preview (Back in its footer): every dialog is in it. A path field for a file to open, a folder or a new workspace has Browse… beside it, which shows the Windows picker over the window (ADR 0024); a file picked to open, or to save a workspace to, is used at once, a folder is put in its field, and after a cancel Browse… has the keyboard again. Typing the path still works: its title, what it does in one line in Secondary text, its fields with what is wrong under the field it is about, and its buttons at the bottom right; in a small window the fields scroll under the title and the buttons stay. Tab goes through the window from the top down: menu bar, row of tabs, sources sidebar, Events chart, log, search bar, results panel; the status bar has no control.

The window as built; filters and bookmarks in the sidebar are not built:

```text
+-----------------------------------------------------------------------+
| File  Edit  View  Search  Analyze  Bookmarks  Help                    |
| Workspace | app.log x | other.log x | Timeline x  Follow  Highlights  Reader settings |
+------------------+-----------------------------------+----------------+
| Sources          | Events chart, off until Ctrl + E  | Setup drawer   |
| app.log   label  +-----------------------------------+ of one file:   |
| other.log label  | ... virtualized log rows ...      | profile cards, |
|                  |                                   | sample, Apply  |
+------------------+-----------------------------------+----------------+
| Search: field ✕ Aa ab| .*   Search   ˄ ˅   count                      |
| Matches | Bookmarks | Chart records | Recent files x                  |
| ... the list of the tab that is shown ...                             |
+-----------------------------------------------------------------------+
| encoding | size | lines | read-only                                   |
+-----------------------------------------------------------------------+
```

Offer raw, unified, search-results and analytics views; allow docked or collapsible panels. Use text labels and icons alongside color. Preserve selections and scroll anchors as results arrive; expose operation progress and cancellation. Avoid spreadsheet-like chrome and excessive visual decoration.

### Small windows

A panel that has the keyboard is always on screen. In a window too small for everything, the status bar, the results panel and the search bar at the bottom keep their room, and the log gives way first, down to one row and its scroll bar. Then the bars above the log (menu bar, row of tabs, notices and what happened to the file) scroll in what is left, and the control that gets the keyboard among them is scrolled into view. An open menu stays in the window, and in a narrow row of tabs the log's controls go to a second line. The list keeps its least height (90) while the window has room for it, and otherwise the rest. The sources sidebar is not drawn in a window narrower than 720, so that the log keeps its width; in a window narrower than 900 the setup drawer takes the place of the log and of the panels below it, keeps at least 220 of height while the bars above scroll, and scrolls its own controls into view. The Events chart above the log yields to the log's row: with less room than its plot needs, it is only its header, which scrolls. Kept by the tests `in_the_smallest_window_*` in `tests/ui/bookmarks.rs`, `tests/ui/search_dock.rs` (the search field and each tab of the results panel), `tests/ui/sources_sidebar.rs`, `tests/ui/setup_drawer.rs`, `tests/ui/profile_editor.rs`, `tests/ui/events_area.rs` (the strip and the expanded chart), `tests/ui/welcome.rs` and `tests/ui/dialogs.rs` (each framed dialog), at 480x320, and in `tests/ui/menus.rs`.

## Brand identity

- **Product:** Logsy, with the lowercase `logsy.` wordmark, its full stop in the accent.
- **Icon:** Confluence: two grey streams meet a violet line on the Background tile. The artwork, its sizes and how to rebuild them are in [`assets/brand`](assets/brand/README.md). `logsy.exe` carries it as its Windows icon, the window shows it in the title bar, the taskbar and Alt + Tab, and the installer shows it in Add or Remove Programs and on its setup screens.
- **Tagline:** Less noise. More signal.
- **Theme:** Neutral violet — plain dark greys with a restrained violet accent, so that the warm colours are left to warnings and errors. It replaced Ember on 2026-12-19.
- **Appearance:** Dark mode exclusively; no light theme or automatic OS light-theme switching. Exception for accessibility: when Windows High Contrast (contrast themes) is active, Logsy uses the system contrast colours instead of this theme. This is an accessibility mode, not a light theme.
- **Platform:** Windows-first, native Rust desktop application, offline-first.
- **Naming:** `logsy` repository and CLI; `logsy.exe` desktop executable. Use the `logsy-*` prefix for Rust crates (see [architecture](docs/how-it-works/architecture.html#crates)). Name availability and trademark clearance remain unverified.

## Color tokens

| Token | Hex | Usage |
|---|---|---|
| Background | `#0E0E0F` | Application canvas |
| Sidebar | `#19191B` | Navigation |
| Surface | `#212124` | Panels and dialogs |
| Hover | `#2A2A2E` | Interactive surfaces |
| Border | `#434348` | Subtle separators |
| Primary accent | `#B09CFF` | Line below the active tab, focus and primary controls |
| Selection | `#3A3160` | Behind selected text and controls that are switched on |
| Primary text | `#E6E6E6` | Main content |
| Secondary text | `#A6A6A8` | Metadata |
| Muted text | `#929292` | Line numbers and secondary details |

Measured WCAG contrast (2026-12-28, surfaces of option B, owner decision D2 of the UI polish): Muted `#929292` is 4.59:1 on Hover and 5.16–6.20:1 on the other surfaces, passing AA for normal text. Primary text, secondary text and the accent pass AA on all surfaces. On Selection, primary text is 9.41:1 and secondary text 4.83:1. Border `#434348` measures 1.45–1.96:1 and is decorative only: no control may rely on a border alone to show its edge; use hover, focus (accent) or spacing instead. The focus line, in the accent, is at least 3.26:1 against everything it is drawn on: every surface, Hover, Selection (a control that is switched on), the search match and every highlight tint, above the 3:1 that WCAG asks of graphical objects (`tests/ui/severity_vision.rs`).

Selection is a dark tint on which text keeps its own colour. It is 1.64:1 against Background, so the status bar also says how much is selected. The active tab is marked by a line, not by its colour alone.

With a contrast theme on, the palette has only the theme's colours, each text on the background that the theme pairs it with ([ADR 0023](docs/decisions.md)): every background is the window colour; text, borders, the edges of idle controls, chart series and every severity word are the window text; muted text is the inactive (grey) text; the accent is the hyperlink colour; selections and search matches are the highlight, with the highlight text on them. Severities stay told apart by their word and by bold or underline. The name of a character that cannot be seen is underlined, since its box would have the window colour.

Line numbers (`tests/ui/line_numbers.rs`) are drawn on Sidebar: Muted text, 5.64:1, and the number of the line with the caret in Primary text, 14.07:1. In a contrast theme they are the grey text on the window colour. In the four contrast themes of Windows 11, as their files in `C:\Windows\Resources\Ease of Access Themes` define them, that is 6.69:1 (Aquatic), 5.43:1 (Desert), 5.32:1 (Dusk) and 8.63:1 (Night sky), and the caret line's number at least 10.43:1. All pass AA. A theme the user edits can have any colours; Logsy cannot check those.

The Neutral violet direction is selected; individual token values remain adjustable after contrast and usability testing. Keep branding tokens separate from semantic severity and chart-series tokens. Use labels, icons and patterns so meaning never depends on color alone. Provide colorblind-friendly severity and chart presets without introducing a light theme. Verify WCAG AA contrast targets for text and interactive elements where applicable; adjust insufficiently contrasting tokens before release.

### Severity and search match tokens

The log view draws the level word of a line in the colour of its severity, and what was searched for on the search match colour. The match that the user is at also has a frame in the accent colour, so that it does not differ by colour alone.

| Token | Hex | On Background | On Selection |
|---|---|---:|---:|
| Information | `#8DB7E6` | 9.23:1 | 5.62:1 |
| Warning | `#E6BC58` | 10.75:1 | 6.54:1 |
| Error | `#FF7D76` | 7.76:1 | 4.72:1 |
| Search match (behind text) | `#665200` | 2.55:1 | – |

Critical has the colour of Error; debug and trace have Muted text. On a selection, where Muted text is only 3.77:1, debug and trace are drawn in Secondary text; the other level words keep their colour.

Warnings and errors are also bold, or underlined where the log font has no bold face of the same width (Cascadia Mono and Lucida Console). The word itself always stays. Text on a search match is drawn in Primary text (6.07:1), because Warning (4.22:1) and Error (3.05:1) fail AA there. These colours have not been checked for colour blindness yet.

### Highlight tokens

The user's highlight rules ([ADR 0020](docs/decisions.md)) mark text in one of five styles. Four put a tint behind the text, and every style has its own underline or italic, so that none is told by colour alone. Text on a tint is drawn in Primary text, as on a search match: on the critical tint, Warning is 4.35:1 and Error 3.14:1. The underline is a thin line in Primary text below the text, drawn over a selection; on a search match or a selection, their colour replaces the tint. Kept by `tests/ui/highlight_tokens.rs`; chosen by the maintainer on 2026-12-23.

| Style | Hex | Primary text on it | On Background | Sign |
|---|---|---:|---:|---|
| critical | `#98273C` | 6.25:1 | 2.47:1 | double underline |
| important | `#702A00` | 8.33:1 | 1.86:1 | underline |
| notice | `#37556C` | 6.28:1 | 2.46:1 | dotted underline |
| positive | `#0C5229` | 7.46:1 | 2.07:1 | dashed underline |
| muted | no tint: Secondary text | 7.71:1 | – | italic |

As seen normally, every tint is at least 10 from every other and from Background, Hover, Selection and the search match (OKLab x 100, as for chart series). With colour blindness simulated they come as close as 4: dark tints under readable text have little lightness to spare, and protanopia and deuteranopia turn critical, important, positive and the search match into similar browns. The underlines tell them apart there. Muted highlights are not tinted, because every dark grey was nearly Hover; their Secondary text differs from the Muted text of line numbers by its colour and its italic.

### Chart-series tokens

The series of a chart, in this order. Each has its own marker and line pattern, and the legend names it, so that a series is never told by colour alone. **Provisional**: the maintainer kept them on 2026-12-22 after seeing them drawn; they may change after use on real screens.

| Series | Hex | On Background | On Surface | Marker | Line |
|---|---|---:|---:|---|---|
| 1 aqua | `#4BFFD2` | 15.19:1 | 12.64:1 | circle | solid |
| 2 magenta | `#E11E78` | 4.28:1 | 3.56:1 | square | dashed |
| 3 yellow | `#FFFF5A` | 18.10:1 | 15.07:1 | triangle | dotted |
| 4 blue | `#1E78B4` | 4.04:1 | 3.37:1 | diamond | dash-dot |
| 5 ochre | `#B47800` | 5.17:1 | 4.30:1 | cross | long dash |
| 6 violet | `#A500FF` | 3.72:1 | 3.09:1 | plus | dash-dot-dot |

Every series is at least 3:1 against Background and Surface (WCAG 2 for graphical objects). Distances are measured in OKLab (x 100), as seen normally and with protanopia, deuteranopia and tritanopia simulated (Machado, Oliveira and Fernandes 2009, severity 1.0). Every series is at least 15 from every other and from Information, Warning, Error, the accent and the search match as seen normally, and at least 10 with each simulation. The test `tests/ui/series_tokens.rs` keeps these values.

The Events chart draws its bars in the severity colours, with debug and trace in Muted text and events without a level in Secondary text, and its query line in series 1. Against those text colours two pairs are close: 5 ochre is 13.7 from Muted text as seen normally, and with deuteranopia, 2 magenta is 5.5 from Muted text. A chart that draws both tells them apart by pattern and label: bars are patterned blocks named in the legend, series are lines with markers. Within a bar, neighbours in the stack are at least 8 apart in every vision, except the two greys at its top: Debug and trace (Muted text) and No level (Secondary text) are 6.6 apart in every vision. Their patterns differ (solid and dots), as do their place in the stack, the legend, and the numbers written below the chart for the chosen bucket.

### Chart fill patterns

Each group of the Events chart's stack also has a fill pattern, drawn in its colour on Background, so that the chart does not rely on colour in any theme. In a contrast theme every level has the theme's text colour, and the pattern is what is left. Ink falls with severity: Error is solid, then crosshatch, hatch and dots. The legend draws the same pattern before the level word. The patterns are tokens (`LEVEL_FILLS` in `tokens/fill_patterns.rs`); the bars and the legend draw them with the same code.

| Group, from the bottom | Pattern |
|---|---|
| Critical | solid, cut by diagonal lines of Background |
| Error | solid |
| Warning | crosshatch |
| Information | diagonal hatch |
| Debug and trace | solid |
| No level | dots |

Hatch lines run from top left to bottom right, 5 apart along the width. Crosshatch is a grid of level and upright lines 5 apart, so that it shares no line with the hatch, and dots are squares of 2 on a grid of 5 between its lines. Critical's lines run the other way and are 4 apart, as before. A patterned block has an edge of a thin line in its colour, so that a low block is still seen. With colour removed, every pair of Critical, Error, Warning, Information and No level differs by at least 0.15 of ink per pixel, on average, in a legend sample and in narrow and wide bars (`tests/ui/fill_patterns.rs`).

Debug and trace is solid like Error. It is told from Error by its colour (Muted text, Inactive text in a contrast theme), its place at the top of the stack, far from Error, and its name; it was not part of the owner's decision. A bar narrower than about 4 pixels, or a part of it lower than that, shows little of its pattern: the numbers below the chart name every level of the chosen bucket.

The Metrics chart draws its metrics as series 1 to 6, in order, each with the marker and line pattern of its row and its name and unit in the legend. Its histogram draws the bars of one metric in that metric's series colour; the plot's name, the totals under it and the values of the chosen bins name the metric, so the colour tells nothing alone. Its heatmap shades each cell in up to four steps mixed from Background to that series colour, the darkest being the colour itself; the legend names the counts of each step, and the counts of the chosen buckets are written per bin. The top values of a field are bars in series 1, by rank; their values and counts are written below and named for screen readers.

## Typography

| Component | Font | Default size (logical px) |
|---|---|---:|
| Application interface | Segoe UI | 13 |
| Panel headings | Segoe UI Semibold | 14 |
| Log content | Consolas | 14 |
| Line numbers | Consolas | 12 |
| Timestamps | Consolas | 14 |
| Regex editor | Consolas | 14 |
| Graph labels | Segoe UI | 12 |
| Metric values | Consolas | 14 |

Use installed Consolas by default, with Cascadia Mono and an available system monospace font as fallbacks. Do not redistribute Consolas without appropriate rights. Load Segoe UI from Windows too; no font is bundled (ADR 0001). Respect Windows DPI scaling and user font preferences.

## Log viewer and interaction rules

- Adjustable log font size (10–24 logical px), line spacing and monospace font selection, in the Reader settings (Ctrl + Comma, View ▸ Reader settings…, or the button in the row of tabs). Line spacing is the space between two lines of log text, 0–12 logical px, 2 by default. Sizes are whole pixels, clamped to these ranges whatever `settings.toml` says. The fonts offered are the monospaced fonts of the log font list (Consolas, Cascadia Mono, Lucida Console, Courier New) that are installed; a saved font that is missing falls back to Consolas, or the next installed one, with a notice. The choices are kept in `settings.toml` (schema version 2).
- Disable ligatures; preserve character alignment across log columns; word wrap off by default with a user-controlled toggle ("Wrap long lines" in the Reader settings, kept in `settings.toml`). A wrapped line breaks at any character at the right edge of the view, not only at spaces, so every row but its last is full. Its number and bookmark stay beside its first row; the line spacing separates lines, not the rows of one line. There is no horizontal scroll bar while lines wrap. Only the lines in view are laid out, each with at most as many characters as the whole view can show, and the view holds exactly the lines that fit: paging moves by the lines in view, and at the end of a file the last line stays at the bottom. A line higher than the view shows only its start; turn wrapping off to scroll along it.
- `Ctrl + Mouse Wheel` zooms the log viewer; maintain scroll anchors during zoom and live updates.
- Compact, information-dense layouts; resizable and collapsible panels; subtle 4–6 px corner radii.
- Minimal animations, subtle borders and restrained accent usage. No decorative gradients, glassmorphism, glow effects or excessive pill-shaped controls.
- Customizable syntax highlighting within the dark-only design; semantic colors must not conflict with selection or brand accent colors.
- Test keyboard focus, high DPI, long sessions and dense log/graph views on Windows before finalizing visual tokens.
