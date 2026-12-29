# Architecture decisions

Logsy records significant, hard-to-reverse decisions as numbered architecture decision records (ADRs). Code comments refer to them as `ADR NNNN`. This page gives each one in a line. The reasoning behind the main ones is in [How Logsy works: Architecture](how-it-works/architecture.html#why).

| ADR | Decision | Status |
|---|---|---|
| 0001 | Desktop UI: egui 0.38 and eframe on glow (OpenGL 3.3), built without wgpu. Only `logsy-app` may depend on the UI toolkit. | Accepted |
| 0002 | Concurrency: standard library threads, bounded channels and Rayon for data-parallel scans, with no async runtime. | Accepted |
| 0003 | Parser profiles: strict, versioned TOML, parsed by `toml` without serde and mapped by hand. Unknown keys are errors. | Accepted |
| 0004 | Time zones: `jiff` with its bundled tz database, so results never depend on the machine. Windows zone names map to IANA through a vendored CLDR table. | Accepted |
| 0005 | Event references: `EventRef` is a source span plus a line range in `logsy-model`. Parsed attributes are derived from the bytes, never stored in it. | Accepted |
| 0006 | File identity: 128-bit Win32 file IDs in `logsy-platform::file_id`, the first module allowed `unsafe`. Remote files fall back to size and time heuristics. | Accepted |
| 0007 | Directory notifications: `ReadDirectoryChangesW` on one thread per folder, as hints only. An overflow means "reconcile every source". | Accepted |
| 0008 | Percentiles: a standard-library DDSketch per time bucket, with a relative-error bound the chart states. | Accepted |
| 0009 | Evidence export: a new folder with the records' exact bytes and a JSON Lines manifest of their provenance. Nothing is overwritten. | Accepted |
| 0010 | Regex: the `regex` crate stays the only engine, with no PCRE2 for now. Boolean queries and multiline search are designed but not built. | Accepted |
| 0011 | Versioned documents: `logsy-document` holds the strict TOML reader and writer shared by profiles and `settings.toml`. | Accepted |
| 0012 | Workspaces: one SQLite database through `rusqlite`, with SQLite bundled, checked before use and holding no log text. | Accepted |
| 0013 | Search profiles: a strict TOML document compiled by `logsy-search`. Limits come from the user, never from the file. | Accepted |
| 0014 | Chart configurations: a strict TOML document with every aggregation setting written out, validated by `logsy-analytics`. | Accepted |
| 0015 | Chart data export: RFC 4180 CSV with exact numbers, empty fields for missing values, and a file that discloses the aggregation. | Accepted |
| 0016 | Redaction: raw or redacted is an explicit choice for every export. The preview and the export run the same code, and redaction fails closed. | Accepted |
| 0017 | Compressed sources: gzip first, then ZIP, read without extracting to disk, within limits. Not built yet. | Accepted |
| 0018 | Windows event logs and a command-line tool: a CLI would use every crate except `logsy-app`. Not built yet. | Accepted |
| 0019 | Recent files: `%LOCALAPPDATA%\Logsy\recent.toml`, paths only, and a closed source is recognised again by its identity and a digest. | Accepted |
| 0020 | Highlight rules: `logsy-search` finds the spans, `logsy-workspace` stores the rules. The first matching rule wins each character. | Accepted |
| 0021 | Saved investigations: sources, tabs, filters and places in the workspace database, read back identical. Paths are never opened unasked. | Accepted |
| 0022 | Persistent bookmarks and notes: saved with a digest of their bytes, and flagged stale rather than moved when a file changed. | Accepted |
| 0023 | High Contrast: `logsy-platform::system_contrast` reads whether it is on and six system colours, and changes nothing. | Proposed |
| 0024 | File pickers: the Windows open, folder and save pickers through `rfd`, without default features, only in `logsy-platform::file_picker`, owned by the window. Typed paths stay. | Proposed |

## Adding a decision

Write an ADR before a change that is hard to reverse:
- choosing or replacing a framework, runtime or storage format;
- changing a crate boundary or the allowed dependencies in `tools/arch-check/allowed-dependencies.txt`;
- changing a shared contract in `logsy-model`;
- relaxing a rule in the [engineering standards](engineering-standards.md), such as allowing `unsafe` in a new module.

Propose it in a pull request that adds a row here with the next number, status Proposed, and explains the context, the decision, the alternatives and the consequences in the description. Small, easily reversed choices belong in the pull request description alone.
