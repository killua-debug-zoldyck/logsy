use std::error::Error;
use std::fmt;

use logsy_search::RegexLimits;

/// Default largest profile text, in bytes: far above any hand-written profile
/// while bounding what an untrusted file can make Logsy parse. **Provisional
/// until a benchmark** confirms it.
pub const DEFAULT_MAX_PROFILE_LEN: usize = 64 * 1024;

/// Largest configurable profile text, in bytes.
pub const MAX_PROFILE_LEN_CEILING: usize = 1024 * 1024;

/// Default most fields in one profile. Every field's pattern runs on every
/// event, so the count bounds the cost per event. **Provisional until
/// a benchmark** confirms it.
pub const DEFAULT_MAX_PROFILE_FIELDS: usize = 64;

/// Largest configurable number of fields.
pub const MAX_PROFILE_FIELDS_CEILING: usize = 256;

/// Validated limits on loading one untrusted profile.
///
/// Every pattern in a profile compiles within [`regex`](Self::regex), whose
/// default is search's (`RegexLimits::default`), so a profile's compiled
/// patterns take at most `(fields + 2) × size limit` bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProfileLimits {
    max_profile_len: usize,
    max_fields: usize,
    regex: RegexLimits,
}

impl ProfileLimits {
    /// Limits of `max_profile_len` bytes of text, `max_fields` fields and
    /// `regex` for each pattern.
    ///
    /// # Errors
    ///
    /// Returns [`ProfileLimitsError`] if a count is zero or above its
    /// ceiling ([`MAX_PROFILE_LEN_CEILING`], [`MAX_PROFILE_FIELDS_CEILING`]).
    pub fn new(
        max_profile_len: usize,
        max_fields: usize,
        regex: RegexLimits,
    ) -> Result<Self, ProfileLimitsError> {
        check(
            "profile size limit",
            max_profile_len,
            MAX_PROFILE_LEN_CEILING,
        )?;
        check(
            "profile field limit",
            max_fields,
            MAX_PROFILE_FIELDS_CEILING,
        )?;
        Ok(Self {
            max_profile_len,
            max_fields,
            regex,
        })
    }

    /// The largest profile text accepted, in bytes.
    pub fn max_profile_len(&self) -> usize {
        self.max_profile_len
    }

    /// The most fields a profile may define.
    pub fn max_fields(&self) -> usize {
        self.max_fields
    }

    /// The limits each pattern compiles within.
    pub fn regex(&self) -> RegexLimits {
        self.regex
    }
}

impl Default for ProfileLimits {
    fn default() -> Self {
        Self {
            max_profile_len: DEFAULT_MAX_PROFILE_LEN,
            max_fields: DEFAULT_MAX_PROFILE_FIELDS,
            regex: RegexLimits::default(),
        }
    }
}

fn check(setting: &'static str, value: usize, max: usize) -> Result<(), ProfileLimitsError> {
    if (1..=max).contains(&value) {
        Ok(())
    } else {
        Err(ProfileLimitsError {
            setting,
            value,
            min: 1,
            max,
        })
    }
}

/// A [`ProfileLimits`] value outside its allowed range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProfileLimitsError {
    /// Which setting.
    pub setting: &'static str,
    /// The requested value.
    pub value: usize,
    /// The smallest value allowed.
    pub min: usize,
    /// The largest value allowed.
    pub max: usize,
}

impl fmt::Display for ProfileLimitsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "invalid {} of {}: it must be between {} and {}",
            self.setting, self.value, self.min, self.max
        )
    }
}

impl Error for ProfileLimitsError {}
