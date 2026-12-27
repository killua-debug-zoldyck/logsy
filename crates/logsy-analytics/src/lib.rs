//! Analytics engine for Logsy.
//!
//! The metric extraction schema: a [`MetricSpec`]
//! describes a numeric value to chart, as text from a form or saved
//! configuration, and [`MetricDefinition::new`] validates it into a
//! [`MetricDefinition`]:
//!
//! - the name is an identifier, like a parser profile field's;
//! - the values come from a named capture of a regular expression (such as
//!   `QueueDepth=(?<depth>\d+)`), compiled with the same checks and limits
//!   as search and profile patterns, or from a parser profile field;
//! - the type is `integer` or `float`, and the unit comes from the parser's
//!   unit catalogue.
//!
//! A field metric is checked against each source's profile with
//! [`MetricDefinition::resolve`], which yields its effective type and unit
//! and rejects unknown or text fields and contradicting types or units.
//! Every error is a typed [`MetricError`] whose message says how to fix it.
//!
//! # Extraction
//!
//! [`extract_metric`] reads a metric from several sources, each
//! grouped into records by its own profile, and streams one
//! [`MetricSample`] per record that has a value and a placeable timestamp.
//! Each sample links exactly to its event (`logsy_model::EventRef`) and to
//! the value's original bytes. Records without a usable value or timestamp
//! are counted in [`MetricCounts`], never turned into zeros, and every
//! source is reported once in a [`MetricSourceReport`].
//!
//! # Aggregation
//!
//! A [`MetricAggregator`] puts samples into validated [`TimeBuckets`] and
//! yields a [`BucketSeries`]: per bucket, exact [`MetricStats`] (count,
//! minimum and maximum linked to their samples, sum and mean) and quantile
//! estimates from a bounded-memory DDSketch, labelled with their error
//! bound in a [`QuantileLabel`] (ADR 0008).
//!
//! # Downsampling
//!
//! [`downsample_extrema`] reduces a large series to each bucket's minimum
//! and maximum sample for drawing, and [`ExtremaDownsampler`] does
//! the same for samples handed over one at a time; statistics always come
//! from the full data.
//!
//! # Distributions
//!
//! [`ValueHistogram`] and [`ValueHeatmap`] count samples per [`ValueBins`]
//! bin (and per time bucket), and [`top_values`] ranks a field's values
//! across sources, all with exact totals.
//!
//! # From a chart to its records
//!
//! [`drill_down`] finds the records behind any [`ChartPart`] by
//! reading the sources again. A chart made from [`FrozenSources`] and its
//! records agree exactly, or nothing is returned and the reason is given.
//! [`sample_record`] leads from a sample, such as a downsampled point, to its
//! record, and [`TimeBuckets::time_range`] from selected buckets to a time
//! filter.
//!
//! # Event frequency
//!
//! [`count_events`] counts events per time bucket by severity and by search
//! query, the data of event frequency charts. [`event_extent`] finds
//! the first and last instant of the events, which the buckets must cover
//! when no range is given. Both read the sources with the same loop, place
//! the same events at the same instants and report the bytes read.
//!
//! This crate depends on `logsy-parser` (ANALYTICS → PARSE in
//! `docs/how-it-works/architecture.html`) and `logsy-model`, and on no UI framework.

mod aggregation_error;
mod aggregation_limits;
mod distribution_limits;
mod downsampling;
mod drill_down;
mod drill_down_cap;
mod drill_down_error;
mod event_extent;
mod event_frequency;
mod exact_sum;
mod first_event;
mod metric_aggregation;
mod metric_definition;
mod metric_error;
mod metric_extraction;
mod metric_order;
mod metric_sample;
mod metric_source_report;
mod metric_spec;
mod metric_stats;
mod metric_value;
mod placed_events;
mod quantile;
mod quantile_sketch;
mod severity_counts;
mod sketch_store;
mod time_buckets;
mod top_values;
mod value_bins;
mod value_heatmap;
mod value_histogram;

pub use aggregation_error::AggregationError;
pub use aggregation_limits::{
    AggregationLimits, DEFAULT_MAX_BUCKETS, DEFAULT_MAX_SKETCH_BINS, DEFAULT_RELATIVE_ACCURACY,
    MAX_BUCKET_WIDTH, MAX_BUCKETS_CEILING, MAX_RELATIVE_ACCURACY, MAX_SKETCH_BINS_CEILING,
    MIN_BUCKET_WIDTH, MIN_RELATIVE_ACCURACY, MIN_SKETCH_BINS,
};
pub use distribution_limits::{
    DEFAULT_MAX_DISTINCT_VALUES, DEFAULT_MAX_HEATMAP_CELLS, DEFAULT_MAX_HISTOGRAM_BINS,
    DEFAULT_MAX_VALUE_LEN, DistributionLimits, MAX_DISTINCT_VALUES_CEILING,
    MAX_HEATMAP_CELLS_CEILING, MAX_HISTOGRAM_BINS_CEILING, MAX_VALUE_LEN_CEILING,
};
pub use downsampling::{DownsampledSeries, ExtremaDownsampler, downsample_extrema};
pub use drill_down::{
    ChartPart, Contributors, ContributorsNotice, DrillDownOutcome, drill_down, sample_record,
};
pub use drill_down_cap::{DEFAULT_DRILL_DOWN_CAP, DrillDownCap, MAX_DRILL_DOWN_CAP};
pub use drill_down_error::DrillDownError;
pub use event_extent::{EventExtent, event_extent};
pub use event_frequency::{
    EventFrequency, FrequencyBucket, FrequencyOutcome, FrequencySourceReport, count_events,
};
/// The sources that analytics reads over time, frozen or not, and the events
/// it could not place, as the parser defines them for the timeline too.
pub use first_event::{FirstEvent, first_event};
pub use logsy_parser::{FrozenSources, SourceChange, TimedSource, UntimedCounts};
pub use metric_aggregation::{BucketSeries, BucketSummary, MetricAggregator};
pub use metric_definition::{MetricDefinition, MetricSource, ResolvedMetric};
pub use metric_error::MetricError;
pub use metric_extraction::extract_metric;
pub use metric_sample::MetricSample;
pub use metric_source_report::{
    MetricCounts, MetricSourceError, MetricSourceOutcome, MetricSourceReport,
};
pub use metric_spec::{MetricSourceSpec, MetricSpec};
pub use metric_stats::{MetricExtremum, MetricStats};
pub use metric_value::MetricValue;
pub use quantile::{QUANTILE_METHOD, Quantile, QuantileLabel};
pub use severity_counts::SeverityCounts;
pub use time_buckets::TimeBuckets;
pub use top_values::{
    TopValue, TopValues, TopValuesError, TopValuesOutcome, TopValuesSourceReport, top_values,
};
pub use value_bins::{BinPlacement, ValueBins};
pub use value_heatmap::ValueHeatmap;
pub use value_histogram::ValueHistogram;
