use logsy_app::{
    DEFAULT_TASK_QUEUE_CAPACITY, DEFAULT_UPDATE_QUEUE_CAPACITY, DEFAULT_WORKERS,
    OrchestratorConfig, OrchestratorError,
};

#[test]
fn zero_workers_is_rejected() {
    let error = OrchestratorConfig::new(0, 1, 1).unwrap_err();
    assert!(
        matches!(
            error,
            OrchestratorError::InvalidConfig {
                field: "workers",
                value: 0,
                ..
            }
        ),
        "got {error:?}"
    );
}

#[test]
fn zero_capacities_are_rejected() {
    assert!(matches!(
        OrchestratorConfig::new(1, 0, 1).unwrap_err(),
        OrchestratorError::InvalidConfig {
            field: "task_queue_capacity",
            ..
        }
    ));
    assert!(matches!(
        OrchestratorConfig::new(1, 1, 0).unwrap_err(),
        OrchestratorError::InvalidConfig {
            field: "update_queue_capacity",
            ..
        }
    ));
}

#[test]
fn values_above_the_ceilings_are_rejected() {
    assert!(OrchestratorConfig::new(10_000, 1, 1).is_err());
    assert!(OrchestratorConfig::new(1, 10_000_000, 1).is_err());
    assert!(OrchestratorConfig::new(1, 1, 10_000_000).is_err());
}

#[test]
fn defaults_are_the_documented_constants() {
    let config = OrchestratorConfig::default();
    assert_eq!(config.workers(), DEFAULT_WORKERS);
    assert_eq!(config.task_queue_capacity(), DEFAULT_TASK_QUEUE_CAPACITY);
    assert_eq!(
        config.update_queue_capacity(),
        DEFAULT_UPDATE_QUEUE_CAPACITY
    );
    assert!(
        OrchestratorConfig::new(
            DEFAULT_WORKERS,
            DEFAULT_TASK_QUEUE_CAPACITY,
            DEFAULT_UPDATE_QUEUE_CAPACITY
        )
        .is_ok()
    );
}
