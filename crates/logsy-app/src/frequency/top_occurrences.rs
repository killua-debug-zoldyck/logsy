//! The top occurrences of a field in the Events chart: counted over
//! every event of the same frozen sources as the events, in one more pass,
//! whatever their time.

use logsy_analytics::{DistributionLimits, TimedSource, TopValues, TopValuesOutcome, top_values};
use logsy_model::{CancellationToken, SourceId};
use logsy_parser::SearchConfig;

use crate::Progress;
use crate::source_reading::{Passes, Readable, failure};

/// The most values that are ranked and shown; the others are counted as
/// not shown. **Provisional**: as many as a chart of bars has room to name.
pub const TOP_VALUES: usize = 20;

/// The most frequent values of one field.
#[derive(Clone, Debug)]
pub struct TopOccurrences {
    pub(crate) field: String,
    pub(crate) values: TopValues,
    pub(crate) not_defined: Vec<(SourceId, String)>,
}

impl TopOccurrences {
    /// The field, as entered.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The values, most frequent first, with exact totals.
    pub fn values(&self) -> &TopValues {
        &self.values
    }

    /// The sources whose profile has no such field, with their labels;
    /// none of their events has a value.
    pub fn not_defined(&self) -> &[(SourceId, String)] {
        &self.not_defined
    }
}

/// The top occurrences of `field` in `inputs`, or `None` if it was
/// cancelled. A source that cannot be read again leaves none, with why in
/// words: its values would be in part.
pub(crate) fn count_top<P: FnMut(Progress)>(
    inputs: &[TimedSource<'_>],
    readable: &[Readable],
    (field, search): (&str, &SearchConfig),
    cancel: &CancellationToken,
    passes: &mut Passes<'_, P>,
) -> Option<Result<TopOccurrences, String>> {
    let fields: Vec<_> = inputs.iter().map(|input| input.source).collect();
    let limits = DistributionLimits::default();
    let (values, reports) = top_values(&fields, field, TOP_VALUES, &limits, search, cancel);
    passes.end_pass(inputs);
    // `top_values` tells no progress: the pass is told as read once done.
    passes.tell(0);
    let mut not_defined = Vec::new();
    for report in reports {
        match report.result {
            Ok(TopValuesOutcome::Cancelled) => return None,
            Ok(TopValuesOutcome::FieldNotDefined) => {
                let label = failure(readable, report.source, &"").label;
                not_defined.push((report.source, label));
            }
            Ok(TopValuesOutcome::Counted { .. }) => {}
            Err(error) => return Some(Err(format!("a source could not be read again: {error}"))),
        }
    }
    Some(Ok(TopOccurrences {
        field: field.to_owned(),
        values,
        not_defined,
    }))
}
