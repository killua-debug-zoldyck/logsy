//! How the user chose to read one source in time order, and a suggestion for
//! it, and which sources a task over all of them reads. Nothing here is
//! applied without the user's choice.

mod frozen_passes;
mod profile_count;
mod read_sources;
mod reading_choice;
mod reading_draft;
mod reading_label;
mod resolved_reading;
mod suggest_reading;
mod your_profiles;

pub(crate) use frozen_passes::{
    Passes, failure, frequency_failures, frozen_extent, is_cancelled, len, read_of, take_failures,
    timed,
};
pub use profile_count::ProfileCount;
pub use read_sources::{FailedSource, LeftOutReason, LeftOutSource};
pub(crate) use read_sources::{Readable, SourceToRead, read_sources};
pub(crate) use reading_choice::check_needs;
pub use reading_choice::{ReadingChoice, ReadingChoiceError};
pub(crate) use reading_draft::{DraftProfile, ReadingDraft};
pub(crate) use reading_label::LabelInput;
pub use reading_label::ReadingLabel;
pub use resolved_reading::ReadingProblem;
pub(crate) use resolved_reading::SourceReading;
pub use suggest_reading::ReadingSuggestion;
pub(crate) use suggest_reading::{SAMPLE_BYTES, suggest_reading};
pub use your_profiles::{MAX_YOUR_PROFILES, YourProfile, YourProfiles};

#[cfg(test)]
mod test_log;
