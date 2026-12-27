use std::error::Error;
use std::fmt;
use std::time::Duration;

/// Refresh rate to use while the display's is unknown, 60 Hz.
/// **Provisional**: the maintainer must confirm it.
pub const DEFAULT_REFRESH_RATE_MILLIHERTZ: u32 = 60_000;

/// Lowest refresh rate accepted, 1 Hz. Windows reports 0 or 1 Hz for "the
/// display's default", which says nothing about the real rate.
pub const MIN_REFRESH_RATE_MILLIHERTZ: u32 = 1_000;

/// Highest refresh rate accepted, 1000 Hz, above every display made today.
pub const MAX_REFRESH_RATE_MILLIHERTZ: u32 = 1_000_000;

/// Nanoseconds in one second, times the millihertz in one hertz.
const NANOS_TIMES_MILLIHERTZ: u64 = 1_000_000_000_000;

/// A display's validated refresh rate, the most frames drawn per second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefreshRate {
    millihertz: u32,
}

impl RefreshRate {
    /// A rate in thousandths of a hertz, because displays run at rates such
    /// as 59.94 Hz. What the system reports may be unusable: fall back on
    /// [`RefreshRate::default`] then.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidRefreshRate`] if the rate is outside
    /// [`MIN_REFRESH_RATE_MILLIHERTZ`]`..=`[`MAX_REFRESH_RATE_MILLIHERTZ`].
    pub fn from_millihertz(millihertz: u32) -> Result<Self, InvalidRefreshRate> {
        let accepted = MIN_REFRESH_RATE_MILLIHERTZ..=MAX_REFRESH_RATE_MILLIHERTZ;
        if accepted.contains(&millihertz) {
            Ok(Self { millihertz })
        } else {
            Err(InvalidRefreshRate { millihertz })
        }
    }

    /// The time from one frame to the next.
    pub fn period(self) -> Duration {
        Duration::from_nanos(NANOS_TIMES_MILLIHERTZ / u64::from(self.millihertz))
    }
}

impl Default for RefreshRate {
    fn default() -> Self {
        Self {
            millihertz: DEFAULT_REFRESH_RATE_MILLIHERTZ,
        }
    }
}

/// A refresh rate that no display has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidRefreshRate {
    /// The rate given, in thousandths of a hertz.
    pub millihertz: u32,
}

impl fmt::Display for InvalidRefreshRate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "invalid refresh rate of {} mHz: it must be between {MIN_REFRESH_RATE_MILLIHERTZ} and \
             {MAX_REFRESH_RATE_MILLIHERTZ} mHz",
            self.millihertz
        )
    }
}

impl Error for InvalidRefreshRate {}
