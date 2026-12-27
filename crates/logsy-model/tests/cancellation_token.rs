//! The cancellation token shared by orchestration and engines (ADR 0002).

use logsy_model::CancellationToken;

#[test]
fn tokens_share_cancellation_between_clones() {
    let token = CancellationToken::new();
    let clone = token.clone();
    assert!(!clone.is_cancelled());

    token.cancel();

    assert!(clone.is_cancelled());
    assert!(
        token.is_cancelled(),
        "once cancelled, a token stays cancelled"
    );
}

#[test]
fn tokens_cross_threads() {
    fn assert_shareable<T: Clone + Send + Sync + 'static>() {}
    assert_shareable::<CancellationToken>();

    let token = CancellationToken::default();
    let remote = token.clone();
    let handle = std::thread::spawn(move || remote.cancel());
    handle.join().unwrap();

    assert!(token.is_cancelled());
}
