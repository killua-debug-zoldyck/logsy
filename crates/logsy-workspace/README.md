# logsy-workspace

Investigation workspace for Logsy.

## Evidence export

`export_evidence` writes the selected records (`logsy_model::EventRef`s) of open sources (`EvidenceSource`: a read-only `logsy_io::PositionedReader`, its encoding, its `SourceId` and the `FileGeneration` it is open on) into a **new** folder. Whether they are redacted is a required argument (`EvidenceContent`):

- `records.raw` (`UnredactedRaw`): each record's bytes, exactly as in its source, in selection order, with a line feed between records; or `records.redacted` (`Redacted`): the same with every match of the rules replaced;
- `manifest.jsonl`: JSON Lines with a header, one line per record (source, path, generation, byte span, lines, and its `export_span` in `records.raw`) and a completion line written last, after the records are synced to disk.

An existing destination is refused (`ExportError::DestinationExists`), and sources are only ever read. Records of another generation, of an unknown source, or no longer fully in their source stop the export with a typed `ExportError`; a stopped or cancelled export has no completion line and is never deleted. The format is recorded in [ADR 0009](../../docs/decisions.md).

`RedactionRules` ([ADR 0016](../../docs/decisions.md)) are literals or regular expressions with a replacement each. `preview_redaction` lists the exact spans an export would replace, with the same code that replaces them. A line too long to search stops the export. Read the ADR for what redaction cannot do: secrets split over two lines, in another form, or in file paths stay.

## Chart data

`export_chart_data` ([ADR 0015](../../docs/decisions.md)) writes the numbers behind a chart (`ChartData`: metric series, event frequency, histogram, heatmap or top values) into a **new** folder:

- `data.csv`: exactly the engine's numbers, one row per bucket, bin, cell or value, empty where there is no value;
- `about.csv`: the bucket width and range, the quantile method and accuracy, every count of what was left out, how a picture was drawn, and the sources, ending in `complete,true`;
- `chart.png`, when the caller gives a picture of the chart (`ChartPicture`) with a sentence on how its values were drawn: aggregated, or downsampled and how far. The numbers in `data.csv` are never downsampled.

`export_charts` writes several charts, such as the series of the Metrics chart, into one new folder: each into `chart_1`, `chart_2`… exactly as above, each marked complete by itself.

With `ChartExport::buckets`, a chart over time exports only those time buckets, such as the ones chosen on screen; `about.csv` then also gives the chart's own buckets and range and what the other buckets hold.

Both CSV files are RFC 4180. Text that a spreadsheet would run as a formula gets an apostrophe in front; drop one leading apostrophe to get the original.

## Workspace file

`Workspace` ([ADR 0012](../../docs/decisions.md)) is one SQLite file of investigation metadata, separate from `settings.toml`:

- `Workspace::create` makes a new file and never replaces one; `Workspace::open` never creates one.
- Opening refuses, untouched, a file that is not a Logsy workspace, has a newer schema or is damaged, and brings an older schema up to date in one transaction.
- `save_document`, `document`, `document_names` and `delete_document` keep named documents in Logsy's own versioned formats (`DocumentKind`). Each save is one transaction.

- `save_investigation` and `investigation` ([ADR 0021](../../docs/decisions.md)) keep the `SavedInvestigation`: sources, tabs, filters and view state, without log text. Saving is one transaction; reading checks sizes first and every value after, and touches no source. Look at `SavedInvestigation::paths` before opening anything: network paths are flagged.

The investigation includes its bookmarks on lines and events with the user's notes (`SavedBookmark`, [ADR 0022](../../docs/decisions.md)), with a digest of the marked bytes and never the bytes.

Call the methods from a worker thread: they can wait up to 2 seconds for another writer.

## Search profiles

`SearchProfile` ([ADR 0013](../../docs/decisions.md)) is a reusable search in a versioned text format ([How Logsy works: File formats](../../docs/how-it-works/file-formats.html#search-profiles)), validated by compiling it as a live query within the caller's limits. `export_search_profile` writes new files only, `import_search_profile` reads one, and `Workspace::save_search_profile` and `Workspace::search_profile` keep them in a workspace. Nothing uses a network.

## Highlight rules

`HighlightRules` ([ADR 0020](../../docs/decisions.md)) are ordered patterns with a `HighlightStyle` each, in a versioned text format ([How Logsy works: File formats](../../docs/how-it-works/file-formats.html#highlight-rules)). A style is a semantic name with a cue other than colour. They are validated, imported, exported and saved like search profiles; `HighlightRules::highlighter` gives the `logsy_search::Highlighter` that finds them in a line.

## Chart configurations and parser profiles

`ChartConfiguration` ([ADR 0014](../../docs/decisions.md)) is a metric definition with its aggregation settings ([How Logsy works: File formats](../../docs/how-it-works/file-formats.html#chart-configurations)). It restores to the identical definition or is refused with the key and line; no setting is ever filled in. `SavedParserProfile` keeps a parser profile as the text it was written in. Both are imported, exported to new files only, and saved in a workspace like search profiles.

The crate depends on `logsy-model`, `logsy-document`, `logsy-io`, `logsy-index`, `logsy-search`, `logsy-parser`, `logsy-analytics` and `rusqlite` (bundled SQLite only, which needs a C compiler to build), and on no UI framework.
