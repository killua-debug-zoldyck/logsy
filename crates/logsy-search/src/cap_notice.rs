use std::fmt;

/// The data behind the persistent "showing N of M" notice: the result cap was
/// reached, so only the first `shown` of `total` matches are kept. Results are
/// never cut silently; the UI renders this notice for as long as the
/// results are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapNotice {
    /// Matches kept for display.
    pub shown: u64,
    /// Every match found, including those beyond the cap.
    pub total: u64,
}

/// For example "showing 1,000,000 of 4,213,550 matches — refine the search".
impl fmt::Display for CapNotice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "showing {} of {} matches — refine the search",
            grouped_digits(self.shown),
            grouped_digits(self.total)
        )
    }
}

/// `value` with a comma between groups of three digits, as every notice writes
/// large counts.
pub fn grouped_digits(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
