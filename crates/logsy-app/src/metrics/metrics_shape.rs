//! What the Metrics chart shows of its series: their lines over time, or
//! how the values of one are distributed, in all or per time bucket
//!.

/// What the Metrics chart shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MetricsShape {
    /// A line per series over the time buckets.
    #[default]
    Lines,
    /// How many values of one series are in each value bin.
    Histogram,
    /// How many values of one series are in each time bucket and value bin.
    Heatmap,
}

impl MetricsShape {
    /// Every shape, in the order the tab offers them.
    pub const ALL: [Self; 3] = [Self::Lines, Self::Histogram, Self::Heatmap];

    /// Its name on screen.
    pub fn name(self) -> &'static str {
        match self {
            Self::Lines => "Lines",
            Self::Histogram => "Histogram",
            Self::Heatmap => "Heatmap",
        }
    }

    /// Whether it needs the distribution of the series, which takes one
    /// more pass over the sources per metric.
    pub fn reads_distributions(self) -> bool {
        match self {
            Self::Lines => false,
            Self::Histogram | Self::Heatmap => true,
        }
    }
}
