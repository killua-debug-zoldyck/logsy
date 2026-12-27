//! The Events chart, without drawing: what is counted, the task that
//! counts it, how far it is, the numbers of a bucket, and the top
//! occurrences of a field.

mod active_frequency;
mod bucket_values;
mod frequency_choice;
mod frequency_count;
mod frequency_shape;
mod top_occurrences;

pub use active_frequency::{ActiveFrequency, FrequencyStage};
pub use bucket_values::BucketValues;
pub use frequency_choice::FrequencyChoice;
pub(crate) use frequency_count::{CountAnswer, CountRequest, run as count};
pub use frequency_shape::FrequencyShape;
pub use top_occurrences::{TOP_VALUES, TopOccurrences};
