# logsy-analytics

Analytics engine for Logsy. The metric extraction schema: a `MetricSpec` (as text, from a form or a saved configuration) is validated by `MetricDefinition::new` into a `MetricDefinition`:

- an identifier name (the parser's field-name rule);
- values from a named capture of a regular expression, such as `QueueDepth=(?<depth>\d+)` with group `depth`, compiled by `logsy_parser::CapturePattern::new` with search's checks and limits, or from a numeric parser profile field;
- an `integer` or `float` type, and a unit from the parser's catalogue.

`MetricDefinition::resolve` checks a field metric against each source's profile and yields its effective type and unit (`ResolvedMetric`). Every rejection is a typed `MetricError` whose message says how to fix it.

`extract_metric` reads a metric from several sources (`TimedSource`: a `logsy_parser::FieldSource`, an optional time zone override and reference year), each grouped into records by its own profile through `logsy_parser::read_events`. Each record with a value and a placeable timestamp becomes a `MetricSample`: its `EventRef`, the value's original `ByteSpan`, an exact `MetricValue` (integers stay `i64`) and its `NormalizedTimestamp`. Everything else is counted in `MetricCounts` (missing and invalid values; missing, invalid and unplaced timestamps; truncated records), never turned into a zero. Every source is reported once in a `MetricSourceReport`; a source the metric does not apply to, or that fails, does not stop the others.

`MetricAggregator` aggregates samples, in any order, into validated `TimeBuckets` (half-open, aligned to the range start, at most 4,096 by default). Each `BucketSummary` has exact `MetricStats` (count; minimum and maximum with the sample that reached them; a sum without rounding error; the mean) and quantile estimates from a std-only DDSketch within ±1% by default, with a `QuantileLabel` stating the method and bound, and whether the lowest values were collapsed ([ADR 0008](../../docs/decisions.md)). Samples outside the range are counted. Every limit is validated in `AggregationLimits` and **provisional until benchmarked**. Displaying the label waits for the UI milestone.

`count_events` counts the events of several sources per time bucket: in total, by severity (`SeverityCounts`, with unknown levels apart) and per search `Query` (an event matches when one of its lines is a search result). Events outside the range or without a placeable time are counted apart (`UntimedCounts`). `event_extent` finds the first and last instant of the same events, which buckets over all of them must cover. Both read with one shared loop and tell a callback the bytes read every 1,024 events and after each source. This is the data of the Events chart.

`downsample_extrema` reduces a series, streamed or not, to each bucket's minimum and maximum sample in time order (`DownsampledSeries`), for drawing large series; `ExtremaDownsampler` does the same for samples handed over one at a time, as `extract_metric` hands them; statistics always come from the full data. `examples/downsample_measure.rs` is an opt-in `--release` measurement, not a baseline and not run by `cargo test`.

Distributions: `ValueBins` (validated equal-width value bins, values placed by exact comparison), `ValueHistogram` (counts per bin), `ValueHeatmap` (counts per time bucket and bin) and `top_values` (a field's most frequent values across sources, each with its first occurrence). Values below and above the bins, samples outside the time range, and values not tracked or too long are counted, so every total is exact. The limits are in `DistributionLimits`, **provisional until benchmarked**. Rendering waits for the UI milestone. Definitions are saved by `logsy-workspace`.

`drill_down` finds the records behind any part of a chart (`ChartPart`) by reading its `FrozenSources` again with the code that made the chart. It returns exactly as many as the chart says, at most `DrillDownCap` of them with a notice, or reports the sources that changed. `sample_record` leads from a sample to its record, and `TimeBuckets::time_range` from selected buckets to a timeline filter.

The crate depends on `logsy-parser` (ANALYTICS → PARSE in [How Logsy works: Architecture](../../docs/how-it-works/architecture.html)) and `logsy-model` (event references in its API), and on no UI framework. `logsy-io`, `logsy-search` and `log-gen` are dev-dependencies, to open test sources and build test queries.
