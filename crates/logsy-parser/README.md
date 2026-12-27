# logsy-parser

Parser profiles for Logsy. Today this is the versioned profile schema: `ParserProfile::parse` reads a TOML profile (schema version 1, documented in [How Logsy works: Parser profiles](../../docs/how-it-works/parser-profiles.html)) into typed rules for the timestamp (`TimestampRule`: a named-capture pattern, a validated `TimestampFormat` and an optional time zone), the severity (`SeverityRule`), named fields (`FieldRule`: name, pattern, `FieldType` and optional `Unit`) and the `RecordBoundary`.

Profiles are untrusted input. Their size and field count are bounded by validated `ProfileLimits` (defaults provisional until benchmarked), unknown keys are rejected, and every pattern compiles through `logsy_search::compile_regex` within the same limits as search and must contain the named capture holding its value. The first problem is returned as a `ProfileError` with the key's dotted path, its line and column, and how to fix it.

Rules extract from one physical line: `TimestampRule::extract` reads the captured text in the profile's format into a `ParsedTimestamp` (a `UtcTimestamp` instant, or a `CivilDateTime` without offset or year, for normalization), and `SeverityRule::extract` maps common spellings to an ordered `Severity`. Lines without a match are flagged `Missing`; text that cannot be read is flagged `Invalid` (with the reason, such as month 13 or 30 February) or `Unrecognized`, with its span.

`find_level` finds the level word of a raw line without a profile, so that a view can colour it. It uses the same spellings and is careful rather than complete: it looks at the first 100 characters (`LevelSearchLimit`, provisional) and takes only whole words of more than one letter that are alone in square brackets or written in capitals, and no word in capitals that follows an ordinary word. A line without a result can still have a level.

`group_records` groups a source's physical lines, read through `logsy-index`'s `LineStream`, into `LogicalRecord`s by the profile's record boundary: each record is a `logsy_model::EventRef` with its full byte span and line range, so a stack trace stays with its head line byte for byte; lines before the first record start form a headless record. Memory does not depend on record size.

`ChronologicalMerge` merges several sources' `TimedEvent`s into one timeline: time order with stable tie-breaks (source position, then file order), silent re-sorting within a validated `ReorderWindow` (5 s by default), events beyond it flagged `OutOfOrder` with their true time and never dropped, untimed events after their predecessor, and memory bounded by `MergeConfig::max_buffered_events` (defaults provisional until benchmarked).

`build_timeline` builds the unified `Timeline` of several sources over that merge: one 80-byte `TimelineEntry` per shown event (`EventRef`, time, placement, severity, source label) and never text, at most `TimelineCap` of them, with a notice beyond it. `TimelineFilter` hides events by source, `TimeRange`, `SeverityFilter` or a search `Query`, and `TimelineCounts` says how many each filter hides and how many have no time. `Timeline::window`, `first_at_or_after` and `TimelineEntry::event_in` serve a virtual list, lookups by time and the way back to the original record. `Timeline::nearest` finds the event nearest to a time in each source.

`preview_profile` shows what a profile text makes of a source: for each record the timestamp, severity and fields with their source bytes or the exact error, and totals per kind of error. It runs the code of the real run. An invalid profile is reported with its key, line and column.

`read_events` reads one source's records (grouped by its profile) and hands each one's decoded text to a callback as an `EventText` (event reference, text, first line, truncation flag, and the source bytes of any text range); it is the loop shared by field search and metric extraction. `CapturePattern::extract` types a capture's value as a profile field does, for metrics read from a pattern.

`FieldRule::extract` and `search_field` extract named fields (typed, with missing and invalid values flagged) and search one field name across sources with different profiles using a `logsy-search` `Query`, reporting each hit with the value's original byte span and each source's counts.

`CapturePattern::new` and `is_valid_field_name` are public so that metric definitions (`logsy-analytics`) compile and name their patterns by the same rules; search's `RegexLimits`, `PatternError`, `SearchConfig` and `Query` are re-exported for them. `Severity::ALL` lists the six levels in order.

`TimestampNormalizer` places one source's timestamps on the UTC timeline: it keeps instants, applies written offsets, and otherwise uses the profile's `SourceTimeZone` (IANA, from `jiff`'s bundled database, or a fixed offset), flagging daylight-saving folds and gaps in `DstResolution`; it infers missing years from a reference year and the order of events. Windows zone names are mapped to IANA with the vendored CLDR `windowsZones.xml` table (Unicode-3.0, licence text in `LICENSE-UNICODE`; ADR 0004).

`BuiltinProfile` lists the eight profiles Logsy ships for common formats (generic timestamped and ISO 8601 text, JSON Lines, .NET Serilog text, Log4j, IIS W3C, Nginx access and error). Their TOML texts are in `profiles/`, embedded with `include_str!`, and load through `ParserProfile::parse` like any profile; the supported variants and limitations are in [How Logsy works: Parser profiles](../../docs/how-it-works/parser-profiles.html#built-in), and a synthetic fixture for each is in `tests/fixtures/builtin/`.

Synthetic sample profiles are in `tests/fixtures/profiles/`; extraction is also checked against `log-gen` output (a dev-dependency).

The crate depends on `logsy-model`, `logsy-io`, `logsy-index`, `logsy-search`, `logsy-document` (strict, versioned TOML; see [ADR 0003](../../docs/decisions.md)), `regex` and `jiff` (zone rules from its bundled IANA database only), and on no UI framework.
