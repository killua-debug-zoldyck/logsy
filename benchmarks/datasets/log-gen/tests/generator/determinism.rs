use log_gen::GeneratorConfig;

use crate::support::generate_bytes;

#[test]
fn same_config_produces_identical_bytes() {
    let config = GeneratorConfig {
        target_bytes: 64 * 1024,
        ..GeneratorConfig::default()
    };
    assert_eq!(generate_bytes(&config), generate_bytes(&config));
}

#[test]
fn different_seed_produces_different_bytes() {
    let first = GeneratorConfig {
        seed: 1,
        ..GeneratorConfig::default()
    };
    let second = GeneratorConfig {
        seed: 2,
        ..GeneratorConfig::default()
    };
    assert_ne!(generate_bytes(&first).0, generate_bytes(&second).0);
}

/// Pins the exact output for one configuration. If this fails, generated
/// datasets changed: benchmark baselines recorded with the old output are no
/// longer comparable, so change the algorithm only deliberately.
#[test]
fn output_is_stable_across_versions() {
    let config = GeneratorConfig {
        seed: 42,
        target_bytes: 1,
        ..crate::support::plain_config()
    };
    let (bytes, _) = generate_bytes(&config);
    let text = String::from_utf8(bytes).unwrap_or_else(|error| panic!("expected UTF-8: {error}"));
    assert_eq!(
        text,
        "2026-01-01 00:00:00.000 INFO  [worker-5] CorrelationId=09bc585a244823f2 ProcessingTime=1062ms Payment authorised\n"
    );
}
