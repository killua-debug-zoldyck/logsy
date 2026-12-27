use log_gen::{ConfigError, GeneratorConfig, generate};

use crate::support::plain_config;

fn rejects(config: &GeneratorConfig) -> ConfigError {
    match config.validate() {
        Ok(()) => panic!("configuration must be rejected: {config:?}"),
        Err(error) => error,
    }
}

#[test]
fn default_config_is_valid() {
    assert_eq!(GeneratorConfig::default().validate(), Ok(()));
}

#[test]
fn zero_target_size_is_rejected() {
    let error = rejects(&GeneratorConfig {
        target_bytes: 0,
        ..plain_config()
    });
    assert!(error.to_string().contains("size"), "message: {error}");
}

#[test]
fn record_mix_above_one_thousand_per_mille_is_rejected() {
    let error = rejects(&GeneratorConfig {
        malformed_per_mille: 600,
        multiline_per_mille: 300,
        long_line_per_mille: 200,
        ..plain_config()
    });
    assert!(error.to_string().contains("1000"), "message: {error}");
}

#[test]
fn out_of_order_rate_above_one_thousand_is_rejected() {
    rejects(&GeneratorConfig {
        out_of_order_per_mille: 1001,
        ..plain_config()
    });
}

#[test]
fn zero_interval_is_rejected() {
    rejects(&GeneratorConfig {
        interval_ms: 0,
        ..plain_config()
    });
}

#[test]
fn generate_validates_before_writing() {
    let mut output = Vec::new();
    let result = generate(
        &GeneratorConfig {
            target_bytes: 0,
            ..plain_config()
        },
        &mut output,
    );
    assert!(result.is_err());
    assert!(output.is_empty());
}
