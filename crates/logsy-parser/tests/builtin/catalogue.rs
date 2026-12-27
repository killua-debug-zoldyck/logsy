//! The catalogue of built-in profiles: each one is valid profile text.

use std::collections::HashSet;

use logsy_parser::{BuiltinProfile, ParserProfile, ProfileLimits, RegexLimits};

use crate::support::load;

#[test]
fn every_builtin_profile_loads_with_the_default_limits() {
    for builtin in BuiltinProfile::ALL {
        let profile = load(builtin);
        assert!(!profile.name().is_empty(), "{builtin:?}");
        assert!(
            profile.timestamp().is_some(),
            "{builtin:?}: every built-in format has timestamps"
        );
    }
}

#[test]
fn builtin_profiles_are_ordinary_profile_text() {
    for builtin in BuiltinProfile::ALL {
        let parsed = ParserProfile::parse(builtin.text(), &ProfileLimits::default());
        assert!(parsed.is_ok(), "{builtin:?}: {parsed:?}");
        assert!(builtin.text().contains("schema_version = 1"), "{builtin:?}");
    }
}

#[test]
fn builtin_profile_names_are_unique() {
    let names: HashSet<String> = BuiltinProfile::ALL
        .into_iter()
        .map(|builtin| load(builtin).name().to_owned())
        .collect();
    assert_eq!(names.len(), BuiltinProfile::ALL.len());
}

#[test]
fn the_catalogue_lists_every_builtin_profile_once() {
    // Adding a variant without listing it in `ALL` fails to compile here.
    let listed = |builtin: BuiltinProfile| match builtin {
        BuiltinProfile::GenericText
        | BuiltinProfile::GenericTextUtc
        | BuiltinProfile::GenericIso8601
        | BuiltinProfile::JsonLines
        | BuiltinProfile::SerilogText
        | BuiltinProfile::Log4j
        | BuiltinProfile::IisW3c
        | BuiltinProfile::NginxAccess
        | BuiltinProfile::NginxError => BuiltinProfile::ALL.contains(&builtin),
    };
    assert!(BuiltinProfile::ALL.into_iter().all(listed));
    let unique: HashSet<BuiltinProfile> = BuiltinProfile::ALL.into_iter().collect();
    assert_eq!(unique.len(), 9);
}

#[test]
fn builtin_profiles_obey_tighter_limits_like_any_profile() {
    let limits = ProfileLimits::new(64, 64, RegexLimits::default()).expect("valid limits");
    for builtin in BuiltinProfile::ALL {
        assert!(builtin.load(&limits).is_err(), "{builtin:?}");
    }
}

#[test]
fn only_formats_that_define_their_zone_carry_one() {
    // IIS writes W3C times in UTC. The others either write an offset or
    // leave the zone to the source, which the user chooses.
    for builtin in BuiltinProfile::ALL {
        let profile = load(builtin);
        let zone = profile.timestamp().and_then(|rule| rule.timezone());
        let expected = (builtin == BuiltinProfile::IisW3c).then_some("UTC");
        assert_eq!(zone, expected, "{builtin:?}");
    }
}
