use logsy_bench::{CacheState, MAX_RUNS, Measurements, RunPlan};

#[test]
fn order_statistics_do_not_depend_on_input_order() {
    let measured = Measurements::new(vec![5.0, 1.0, 4.0, 2.0, 3.0]).expect("values");
    assert_eq!(measured.count(), 5);
    assert_eq!(measured.min(), 1.0);
    assert_eq!(measured.median(), 3.0);
    assert_eq!(measured.max(), 5.0);
}

#[test]
fn an_even_count_has_the_mean_of_the_middle_two_as_median() {
    let measured = Measurements::new(vec![4.0, 1.0, 2.0, 10.0]).expect("values");
    assert_eq!(measured.median(), 3.0);
}

#[test]
fn the_95th_percentile_is_the_nearest_rank() {
    let values = (1..=100).map(f64::from).collect();
    let measured = Measurements::new(values).expect("values");
    assert_eq!(measured.p95(), 95.0);
    // With few values it is the largest, never an interpolation beyond it.
    let few = Measurements::new(vec![1.0, 2.0, 3.0]).expect("values");
    assert_eq!(few.p95(), 3.0);
}

#[test]
fn no_values_and_non_finite_values_are_refused() {
    assert!(Measurements::new(Vec::new()).is_err());
    assert!(Measurements::new(vec![1.0, f64::NAN]).is_err());
    assert!(Measurements::new(vec![f64::INFINITY]).is_err());
}

#[test]
fn the_number_of_runs_is_validated() {
    assert!(RunPlan::new(0, CacheState::Warm).is_err());
    assert!(RunPlan::new(1, CacheState::Warm).is_ok());
    assert!(RunPlan::new(MAX_RUNS, CacheState::Cold).is_ok());
    assert!(RunPlan::new(MAX_RUNS + 1, CacheState::Cold).is_err());
}
