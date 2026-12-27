use std::cmp::Ordering;

use crate::MetricValue;

/// 2^63, the first float above every `i64`.
const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0;

/// Orders two metric values exactly, also an integer against a float
/// (converting the integer to a float could round it). Floats are finite,
/// and `-0.0` equals `0.0`.
pub(crate) fn compare(a: MetricValue, b: MetricValue) -> Ordering {
    match (a, b) {
        (MetricValue::Integer(a), MetricValue::Integer(b)) => a.cmp(&b),
        (MetricValue::Float(a), MetricValue::Float(b)) => {
            a.partial_cmp(&b).unwrap_or(Ordering::Equal)
        }
        (MetricValue::Integer(a), MetricValue::Float(b)) => integer_float(a, b),
        (MetricValue::Float(a), MetricValue::Integer(b)) => integer_float(b, a).reverse(),
    }
}

fn integer_float(integer: i64, float: f64) -> Ordering {
    if float >= TWO_POW_63 {
        return Ordering::Less;
    }
    if float < -TWO_POW_63 {
        return Ordering::Greater;
    }
    // In [-2^63, 2^63) the integral part fits in an i64 exactly.
    let whole = float.trunc();
    match integer.cmp(&(whole as i64)) {
        Ordering::Equal => 0.0f64
            .partial_cmp(&(float - whole))
            .unwrap_or(Ordering::Equal),
        unequal => unequal,
    }
}
