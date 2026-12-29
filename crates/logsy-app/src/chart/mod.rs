//! What a chart over time buckets shows, without drawing, shared by the
//! Events chart and the charts that come after it: the buckets in
//! view, the one under the cursor and a stretch of them, and the round
//! places of the axes' ticks with their labels.

mod bucket_width;
mod chart_selection;
mod chart_window;
mod time_ticks;
mod value_ticks;

pub use bucket_width::EventsBuckets;
pub(crate) use bucket_width::{CHOSEN_BUCKETS, Span, choose_buckets};
pub use chart_selection::ChartSelection;
pub use chart_window::ChartWindow;
pub use time_ticks::{TimeTick, time_ticks};
pub use value_ticks::{number_ticks, value_ticks};
