# Logsy — Glossary

**Status:** Conditionally approved with the PRD; amendments applied, awaiting confirmation.

These are the canonical terms. Code, documentation, issues and UI text use them with exactly these meanings. If a new concept needs a name, add it here first.

## Lines and events

The most important distinction in Logsy is between a **physical line** and a **logical event**. They are not interchangeable, and each feature states which one it uses.

| Term | Definition |
|---|---|
| Physical line | A run of bytes in one source, ended by LF, CRLF or end of file. Terminators are code units of the source's encoding: in UTF-16, LF is the code unit 0x000A at a code-unit boundary, not the byte 0x0A. The first line starts after any byte order mark. Physical lines are the unit of the reader, of line numbers, of go-to-line and of single-line search. A physical line belongs to exactly one source and one file generation. |
| Line number | The 1-based position of a physical line within one file generation. Line numbers are not stable across generations and never refer to events. Before indexing completes, a line number may be *pending* and positions are byte offsets. |
| Logical event | One log record: one or more consecutive physical lines from the same source, grouped by a record boundary rule (for example, a timestamped line plus the stack trace below it). Logical events are the unit of the unified timeline, of parser profiles, of correlation and of analytics. Every event keeps the full byte span and physical line range it came from (an `EventRef`): from the first byte of its first line to the end of its last line's content, terminators between its lines included. |
| Record boundary | The rule that decides where one logical event ends and the next begins. The default is "every physical line is its own event"; parser profiles can override it (for example, "an event starts at a line matching the timestamp pattern"). |
| Partial record | Bytes at the end of a growing source that do not yet end with a line terminator, or an event whose boundary is not yet known. Partial records are shown as incomplete and never silently dropped. |

## Sources and positions

| Term | Definition |
|---|---|
| Source | One log input the user has opened: a local file, a UNC file or a file found by directory search. A source is read-only. |
| File mask | A file-name pattern such as `*.log` or `app?.txt` (`*` any run of characters, `?` one character, case ignored) that selects or excludes files and folders in a folder walk. Exclusion wins. |
| Reparse point | A Windows file-system entry that redirects elsewhere, such as a symbolic link or junction. Folder walks report them and never follow them. |
| Source status | Whether a followed source can be read now: connected, retrying after consecutive failed polls (an unreachable share, access denied), or disconnected after as many failures as the retry policy allows, until the user retries. A missing path is not a failure. |
| File generation | One identity of a source over time. Rotation, replacement or truncation starts a new generation; the source keeps its place in the workspace. Generations only increase; line numbers, offsets and indexes of an older generation are rejected, never resolved against the new one. |
| File identity | What decides that two opens are the same file: the 128-bit `FILE_ID_INFO` where available, otherwise size/timestamp heuristics, in which case the identity is marked **degraded**. Logsy uses file IDs for local files and the heuristics, flagged degraded, for SMB shares and file systems without IDs. |
| Byte offset | A 64-bit position in the original, undecoded bytes of one file generation. |
| Byte span | A half-open byte range `[start, end)` in one file generation. |
| Provenance | The source, file generation and byte span that a displayed line, event, match, field or chart value came from. Everything Logsy derives has provenance. |
| Session history | Every source opened since Logsy started, closed ones included. It is in memory only. |
| Recent files | The files opened last, across restarts: paths only, in Logsy's own state file, separate from settings and workspaces. Files that are missing or inaccessible stay listed and are shown as such. |
| Source evidence | What is remembered of a source that is not open: its file identity and a digest of its last bytes. It tells whether the file only grew or was truncated or replaced. It holds no log text. |
| Request epoch | A number the orchestrator increases each time a view issues a new request (for example, a replacement search). Results tagged with an older epoch are discarded so they never overwrite newer ones. Not to be confused with a file generation. |
| Offset map | For decoded text, the mapping from positions in the UTF-8 text back to byte offsets in the original file. It differs from the identity for transcoded sources (UTF-16) and wherever invalid bytes were replaced by U+FFFD. |
| Line position | Where a physical line is in one file generation of one source: its line number and the byte offset of its start. Go-to results, bookmarks and scroll anchors are line positions. |
| Selection | Selected text of one file generation: the end where it began (the anchor) and the end that moves (the active end), both as byte offsets, in either order. |
| Line index | The sparse, checkpointed mapping from line numbers to byte offsets for one file generation. It stores one checkpoint every N lines rather than every line, so its memory use stays bounded. |

## Search

| Term | Definition |
|---|---|
| Query | A user-supplied search: literal or regex patterns, options (case, whole word), include/exclude rules and a scope (sources or folders). A line is a result when at least one include pattern matches and no exclude pattern matches it: exclusion takes precedence. |
| Match | One occurrence of a query in one physical line, identified by the byte span of the source bytes it was decoded from. Multiline matches are not supported before an approved ADR. |
| Whole word | A literal match option: where the pattern starts (or ends) with a word character, the text just before (or after) the match must not be a word character. Word characters are Unicode letters and digits and `_`. |
| Truncated line | A line longer than the search's maximum line length. Only its first bytes are searched, and the search counts such lines so the cut is never silent. |
| Current match | The match that the user went to last, in the log or in the list of results. It is selected and has a frame. The next step starts there, unless the user has clicked somewhere else since. |
| Match count | The total number of matches found, including those beyond the result cap. |
| Result cap | The configurable maximum number of matches kept for display. When it is reached, the UI states "showing N of M". The kept matches are the first N in canonical result order, so they do not depend on which source finished first. |
| Search profile | A named, reusable query: include and exclude patterns with their options, in a versioned text format ([search-profiles.md](search-profiles.md)). It holds no sources and no limits. |
| Highlight rule | A pattern that makes text stand out, with a highlight style. Rules are ordered, and the earlier one wins where two overlap. They never hide a line ([highlight-rules.md](highlight-rules.md)). |
| Highlight style | One of a fixed set of names (critical, important, notice, positive, muted) that the design system maps to a colour. Each also has a sign other than colour. Not to be confused with severity, which comes from the log. |
| Context lines | The lines just before and after a match's line, shown with it. A view asks for up to a bounded number on each side. |
| Search within results | Running a new query on only the lines of an earlier search's kept results. |
| Canonical result order | Search results ordered by source, then by position in the source. Navigation and the matches kept under the result cap follow it. |

## Investigation

| Term | Definition |
|---|---|
| Unified timeline | The chronological merge of logical events from several sources, each labelled with its source. It holds references to the events, never their text, and at most a capped number of them, the earliest, with a notice. Filters hide events by source, time, severity or text and count what they hide. |
| Untimed event | A logical event whose time is missing, malformed or cannot be placed. The timeline shows it after the event before it in its source, and no time range contains it. |
| Time range | A stretch of the UTC timeline with its start included and its end excluded: the timeline's time filter, and what selecting part of a chart gives. |
| Source time zone | The time zone a source's clock was set to (an IANA name, a Windows name mapped to IANA, or a fixed offset, from its parser profile). It places timestamps written without an offset on the UTC timeline. Local times that happen twice or never at a daylight-saving change are flagged. |
| Reorder window | The time span within which out-of-order events from one source are silently re-sorted. Events later than the window are placed at their true time and flagged as **out of order**; they are never dropped. Equal timestamps are ordered by source, then by position in the source. |
| Parser profile | A versioned TOML definition of how to read one log format: record boundaries, timestamp, severity and named fields (see [How Logsy works: Parser profiles](how-it-works/parser-profiles.html)). Its `schema_version` says which schema it is written for; Logsy rejects versions it does not read. Logsy ships built-in profiles for common formats, which are ordinary profiles validated the same way. |
| Profile preview | What a parser profile, saved or not, makes of the first records of a source or of a chosen part: each value with its bytes, each error, and totals. It gives the same results as a real run. |
| Severity | How serious an event is: one of six ordered levels (trace, debug, info, warning, error, critical) that the many spellings in logs (`WRN`, `Warning`, `FATAL`) map to. A line whose level is absent or not a known spelling is flagged, not guessed. |
| Level word | The word of a raw line that names its severity, such as `WARN`. The log view colours it. It is looked for without a profile and only near the start of the line; a line in doubt has none. |
| Field | A named value extracted from a logical event by a parser profile, for example `request_id` or `depth`. |
| Correlation | Linking events across sources through equal field values. Correlation shows association, not causation. A field is searched across sources by name, each source extracting it with its own profile's pattern; events without the field are counted as missing, never matched. |
| Metric | A numeric value plotted or aggregated over time, with a unit: read from a named capture or from a numeric parser profile field, typed `integer` or `float`. A missing value is not zero. |
| Time bucket | One interval of an aggregation's time range: half-open (start included, end excluded), all of one width and aligned to the range start, the last one possibly shorter. |
| Quantile sketch | A bounded-memory summary that estimates quantiles (percentiles) with a stated error bound. Logsy uses DDSketch: every estimate is within a relative accuracy (±1% by default) of the exact value, and charts say so. Count, minimum, maximum and mean are always exact. |
| Event frequency | The number of logical events per time bucket, in total, by severity and by search query: the data of frequency charts. An event matching a query on several lines counts once. |
| Downsampling | Reducing a series to fewer points for drawing. Logsy keeps each bucket's minimum and maximum sample (the original samples, with their source links), so extremes are never lost; statistics are always computed from the full data, never from the drawn points. |
| Frozen sources | Sources fixed at the length they had when a chart was made, so that the chart and the records behind it are read from the same bytes while the logs go on growing. |
| Drill-down | Finding the records that part of a chart counts, by reading its sources again. It returns exactly as many as the chart says, or says why it cannot. |
| Top occurrences | A field's most frequent values across sources, each with its exact count and its first event. Values beyond the tracking limits are counted but not ranked, so totals stay exact. |
| Redaction | Replacing every match of the user's rules in exported evidence. The preview lists the exact spans first. A record in which something was replaced is no longer byte-exact, and the manifest says so. |
| Chart data export | A new folder holding the numbers behind a chart as CSV and a description of how they were aggregated and what they leave out. |
| Evidence export | A new folder holding selected records' raw bytes, exactly as in their sources, and a manifest of their provenance (source, path, generation, byte span, lines). It never overwrites anything and never modifies a source; an export without its completion line is incomplete. |
| Chart configuration | A saved metric chart: a metric definition with its bucket width, limits and quantiles, in a versioned text format ([chart-configurations.md](chart-configurations.md)). It restores identical or is refused. |
| Metric sample | One metric value read from one logical event, with the event's time on the UTC timeline and exact links to the event and to the value's original bytes. Events without a usable value or timestamp yield no sample and are counted by reason. |
| Bucket | A fixed time interval that aggregates metric values or event counts. |
| Quantile sketch | The bounded-memory structure used for percentiles. Results are approximate and always shown with their error bound. |
| Follow mode | Live view that keeps the newest physical lines in view as a source grows. Moving up pauses it and keeps the scroll anchor; moving back to the last line, or the Follow button, resumes it. |
| Refresh period | The time a display shows one frame. The view draws at most one frame in it, and none while nothing visible changes. |
| Scroll anchor | The line position a paused view stays at. Appended lines never move it. After a new file generation it is stale: kept and flagged, never applied to the new file. |
| Bookmark | A reference to a location, stored with its provenance. Bookmarks mark physical lines. Those of a closed source are not listed; they come back if it is opened again in the same session. They can also mark logical events and carry a note, and are saved with the workspace (M6). A bookmark whose source has moved to a later file generation, or whose bytes are others than they were, is **stale**: it keeps its original position and is flagged, never moved. One whose source could not be opened since it was restored is **unverified**. |
| Annotation | The user's own text on a bookmark (a note), kept exactly as written. Notes on a time range are planned, not implemented. |
| Settings | The user's preferences, in `settings.toml`, separate from any investigation. A preference that is not set means Logsy's default. A settings file Logsy cannot use is left alone, and kept beside the new one when settings are saved. |
| Saved investigation | The sources, tabs, filters and places that a workspace brings back, without any log text. Places in a file that changed since are stale. |
| Network path | A path that can make Windows contact another computer: a share, a device or a volume name. In a workspace from someone else it is shown before anything is opened. |
| Saved document | A named text in one of Logsy's own versioned formats (a search profile, a set of highlight rules, a chart configuration, a parser profile) stored in a workspace. |
| Workspace | A saved investigation: sources, tabs, queries, filters, chart definitions, bookmarks and annotations. It is one SQLite file, separate from user preferences in `settings.toml`. Its schema is versioned: an older workspace is brought up to date when opened, and one from a newer Logsy is refused untouched. |
| Evidence export | A copy of selected records, with provenance, written to a new file. The original sources are never modified. |
