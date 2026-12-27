//! Zone names: IANA names, Windows names (mapped to IANA) and fixed
//! offsets resolve; unknown names are rejected with the reason.

use logsy_parser::{
    ParserProfile, ProfileErrorKind, ProfileLimits, SourceTimeZone, TimeZoneError,
    TimestampNormalizer,
};

use crate::support::{naive, utc};

#[test]
fn iana_names_and_fixed_offsets_resolve() {
    for name in [
        "America/Toronto",
        "Europe/London",
        "UTC",
        "Etc/GMT+5",
        "Asia/Kolkata",
        "+05:30",
        "-03:00",
    ] {
        let zone = SourceTimeZone::from_name(name);
        assert!(zone.is_ok(), "{name}: {zone:?}");
        assert_eq!(
            zone.map(|zone| zone.name().to_owned()).ok().as_deref(),
            Some(name)
        );
    }
}

#[test]
fn an_unknown_name_is_rejected() {
    assert_eq!(
        SourceTimeZone::from_name("Mars/Olympus_Mons").err(),
        Some(TimeZoneError::UnknownZone {
            name: "Mars/Olympus_Mons".to_owned()
        })
    );
    assert!(matches!(
        SourceTimeZone::from_name("+25:00"),
        Err(TimeZoneError::UnknownZone { .. })
    ));
}

#[test]
fn windows_names_map_to_their_iana_zone() {
    for (windows, iana) in [
        ("Eastern Standard Time", "America/New_York"),
        ("W. Europe Standard Time", "Europe/Berlin"),
        ("UTC-11", "Etc/GMT+11"),
        ("Russia Time Zone 3", "Europe/Samara"),
        ("India Standard Time", "Asia/Calcutta"),
        ("eastern standard time", "America/New_York"),
    ] {
        let zone =
            SourceTimeZone::from_name(windows).unwrap_or_else(|error| panic!("{windows}: {error}"));
        assert_eq!(zone.name(), windows);
        assert_eq!(zone.iana_name(), Some(iana), "{windows}");
    }
    let iana = SourceTimeZone::from_name("Europe/London").expect("iana");
    assert_eq!(iana.iana_name(), Some("Europe/London"));
    let fixed = SourceTimeZone::from_name("+05:30").expect("fixed");
    assert_eq!(fixed.iana_name(), None);
}

#[test]
fn a_windows_zone_follows_its_iana_rules_including_daylight_saving() {
    let windows = SourceTimeZone::from_name("Eastern Standard Time").expect("windows");
    let mut normalizer = TimestampNormalizer::new(Some(&windows), None);

    let winter = normalizer
        .normalize(naive(Some(2026), (12, 17), (10, 0, 0)))
        .expect("winter");
    let summer = normalizer
        .normalize(naive(Some(2026), (7, 1), (10, 0, 0)))
        .expect("summer");

    assert_eq!(winter.instant(), utc(2026, (12, 17), (15, 0, 0)));
    assert_eq!(summer.instant(), utc(2026, (7, 1), (14, 0, 0)));
}

#[test]
fn an_unknown_windows_style_name_is_rejected_with_an_iana_hint() {
    let error = SourceTimeZone::from_name("Mars Standard Time").err();

    assert_eq!(
        error,
        Some(TimeZoneError::UnsupportedWindowsZone {
            name: "Mars Standard Time".to_owned()
        })
    );
    let message = error.map(|error| error.to_string()).unwrap_or_default();
    assert!(message.contains("IANA"), "{message}");
}

#[test]
fn a_profile_with_an_unresolvable_zone_is_rejected_at_load() {
    let text = "schema_version = 1\nname = \"z\"\n[timestamp]\npattern = '(?<timestamp>.+)'\nformat = '%Y-%m-%d %H:%M'\ntimezone = 'Mars Standard Time'\n";

    let error = ParserProfile::parse(text, &ProfileLimits::default()).expect_err("rejected");

    assert_eq!(error.key(), "timestamp.timezone");
    assert_eq!(
        error.kind(),
        &ProfileErrorKind::TimeZone(TimeZoneError::UnsupportedWindowsZone {
            name: "Mars Standard Time".to_owned()
        })
    );
    assert_eq!(error.location().map(|at| at.line), Some(6));
}

#[test]
fn a_profile_may_name_its_zone_the_windows_way() {
    let text = "schema_version = 1\nname = \"z\"\n[timestamp]\npattern = '(?<timestamp>.+)'\nformat = '%Y-%m-%d %H:%M'\ntimezone = 'W. Europe Standard Time'\n";
    let profile = ParserProfile::parse(text, &ProfileLimits::default()).expect("valid");
    let rule = profile.timestamp().expect("timestamp rule");

    assert_eq!(rule.timezone(), Some("W. Europe Standard Time"));
    assert_eq!(
        rule.zone().and_then(SourceTimeZone::iana_name),
        Some("Europe/Berlin")
    );
}

#[test]
fn a_profile_zone_is_resolved_at_load() {
    let text = "schema_version = 1\nname = \"z\"\n[timestamp]\npattern = '(?<timestamp>.+)'\nformat = '%Y-%m-%d %H:%M'\ntimezone = 'America/Toronto'\n";
    let profile = ParserProfile::parse(text, &ProfileLimits::default()).expect("valid");
    let rule = profile.timestamp().expect("timestamp rule");

    assert_eq!(rule.timezone(), Some("America/Toronto"));
    assert_eq!(
        rule.zone().map(SourceTimeZone::name),
        Some("America/Toronto")
    );
}
