/// Months a year-less timestamp may move backwards before it counts as the
/// next year: a jump from December to January is a rollover, a step from
/// March back to February is an out-of-order event.
const ROLLOVER_MONTHS: u8 = 6;

/// Infers the year of timestamps written without one (syslog), from a
/// reference year and the order of the source's events.
///
/// A month far earlier than the previous one (December → January) starts
/// the next year. A month far later (January → a late December event)
/// belongs to the previous year and does not change the current one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct YearInference {
    year: Option<i32>,
    last_month: Option<u8>,
}

impl YearInference {
    pub(crate) fn new(reference_year: Option<i32>) -> Self {
        Self {
            year: reference_year,
            last_month: None,
        }
    }

    /// The year of the next year-less timestamp, in `month`, or `None`
    /// without a reference year.
    pub(crate) fn year_for(&mut self, month: u8) -> Option<i32> {
        let year = self.year?;
        let Some(last) = self.last_month else {
            self.last_month = Some(month);
            return Some(year);
        };
        if last > month && last - month > ROLLOVER_MONTHS {
            let next = year.checked_add(1)?;
            self.year = Some(next);
            self.last_month = Some(month);
            Some(next)
        } else if month > last && month - last > ROLLOVER_MONTHS {
            year.checked_sub(1)
        } else {
            self.last_month = Some(month);
            Some(year)
        }
    }
}
