use logsy_index::{
    CheckpointInterval, DEFAULT_CHECKPOINT_INTERVAL, IndexError, MAX_CHECKPOINT_INTERVAL,
};

#[test]
fn zero_interval_is_rejected() {
    let error = CheckpointInterval::new(0).unwrap_err();
    assert!(
        matches!(
            error,
            IndexError::InvalidCheckpointInterval { requested: 0, .. }
        ),
        "got {error:?}"
    );
}

#[test]
fn interval_above_the_maximum_is_rejected() {
    assert!(CheckpointInterval::new(MAX_CHECKPOINT_INTERVAL + 1).is_err());
    assert_eq!(
        CheckpointInterval::new(MAX_CHECKPOINT_INTERVAL)
            .unwrap()
            .get(),
        MAX_CHECKPOINT_INTERVAL
    );
    assert_eq!(CheckpointInterval::new(1).unwrap().get(), 1);
}

#[test]
fn default_interval_is_the_documented_constant() {
    assert_eq!(
        CheckpointInterval::default().get(),
        DEFAULT_CHECKPOINT_INTERVAL
    );
}

#[test]
fn a_zero_scan_chunk_is_rejected() {
    assert!(matches!(
        logsy_index::LineScanner::new(0),
        Err(IndexError::InvalidChunkLen { .. })
    ));
}
