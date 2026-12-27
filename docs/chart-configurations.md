# Logsy — Chart Configurations

**Status:** Schema version 1, implemented in `logsy-workspace`. The window draws the Events and Metrics charts, but does not yet save or load chart configurations: the form and the dialogs are still to come. The decision record is [ADR 0014](decisions.md).

A chart configuration is a saved metric chart: which number to read from the logs, and how to aggregate it over time. It holds everything that decides the numbers except the sources and the time range, so the same configuration on the same data gives the same chart on any computer.

## Example

```toml
schema_version = 1
name = "Queue depth per minute"

[metric]
name = "queue_depth"
pattern = 'QueueDepth=(?<depth>\d+)'
group = "depth"
type = "integer"
unit = "count"

[aggregation]
bucket_width_ms = 60000
max_buckets = 4096
relative_accuracy = 0.01
max_sketch_bins = 1024
quantiles = [0.5, 0.95, 0.99]
```

## Keys

| Key | Required | Meaning |
|---|---|---|
| `schema_version` | Yes | `1`, checked first. A newer version is refused with a request to update Logsy |
| `name` | Yes | The configuration's name, 1 to 128 characters |
| `metric.name` | Yes | The metric's name: lowercase letters, digits and underscores |
| `metric.field` | One of the two | A numeric field of each source's parser profile |
| `metric.pattern` and `metric.group` | One of the two | A regular expression and the named capture that holds the number |
| `metric.type` | With a pattern | `"integer"` or `"float"`. With a field, it may be left out; if given, it must match the field's |
| `metric.unit` | No | A unit from the [catalogue](how-it-works/parser-profiles.html#reference). With a field, if given, it must match the field's |
| `aggregation.bucket_width_ms` | Yes | The width of each time bucket, 1 ms to 366 days |
| `aggregation.max_buckets` | Yes | Most buckets in one chart, 1 to 1,000,000 |
| `aggregation.relative_accuracy` | Yes | The quantiles' relative accuracy, 0.0001 to 0.1 |
| `aggregation.max_sketch_bins` | Yes | Bins of each quantile sketch, 16 to 65,536 |
| `aggregation.quantiles` | Yes | The quantiles to draw, from 0.0 to 1.0; at most 32, and `[]` for none |

## Restoring without changing the meaning

- **Nothing is filled in.** A missing aggregation setting is an error, never today's default: the default may have been different when the chart was saved, and some defaults are still provisional.
- **An invalid value is an error**, named with its key and line. It is never replaced or rounded.
- **What is left to the parser profile stays left to it.** A field metric without `type` or `unit` follows each source's profile, and the file says so by leaving them out.
- **Floats are exact.** They are written in the shortest form that reads back to the same bits, and must be written as floats (`1.0`, not `1`).
- **Unknown keys and newer versions are refused**, because ignoring them would change the chart silently.

Two things are outside the file: the metric's regular expression compiles within the **user's** regex limits, and a later version of the engine could compute estimates differently within the same accuracy.

## Parser profiles

Parser profiles already have a versioned schema ([How Logsy works: Parser profiles](how-it-works/parser-profiles.html)), so there is no second format. A profile saved in a workspace or exported is the text it was written in, byte for byte, comments included, and is validated again each time it is loaded.
