//! Profile limits are validated.

use logsy_parser::{
    DEFAULT_MAX_PROFILE_FIELDS, DEFAULT_MAX_PROFILE_LEN, MAX_PROFILE_FIELDS_CEILING,
    MAX_PROFILE_LEN_CEILING, ProfileLimits,
};
use logsy_search::RegexLimits;

#[test]
fn defaults_are_within_the_ceilings() {
    let limits = ProfileLimits::default();

    assert_eq!(limits.max_profile_len(), DEFAULT_MAX_PROFILE_LEN);
    assert_eq!(limits.max_fields(), DEFAULT_MAX_PROFILE_FIELDS);
    let validated = ProfileLimits::new(
        DEFAULT_MAX_PROFILE_LEN,
        DEFAULT_MAX_PROFILE_FIELDS,
        RegexLimits::default(),
    );
    assert_eq!(validated, Ok(limits));
}

#[test]
fn limits_outside_their_range_are_rejected() {
    let regex = RegexLimits::default();

    assert!(ProfileLimits::new(0, 8, regex).is_err());
    assert!(ProfileLimits::new(MAX_PROFILE_LEN_CEILING + 1, 8, regex).is_err());
    assert!(ProfileLimits::new(1024, 0, regex).is_err());
    assert!(ProfileLimits::new(1024, MAX_PROFILE_FIELDS_CEILING + 1, regex).is_err());
    let limits = ProfileLimits::new(1024, 8, regex).expect("valid limits");
    assert_eq!(limits.max_profile_len(), 1024);
    assert_eq!(limits.max_fields(), 8);
    assert_eq!(limits.regex(), regex);
}
