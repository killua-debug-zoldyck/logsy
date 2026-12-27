/// A sum of finite floating-point numbers and 64-bit integers kept without
/// rounding error, as non-overlapping partial sums (Shewchuk's algorithm,
/// as in Python's `math.fsum`). [`total`](Self::total) rounds the exact sum
/// once, to the nearest `f64`.
///
/// Non-overlapping partials differ in exponent by at least 53 bits, so at
/// most about 40 of them exist at once: memory is bounded whatever the
/// number of terms.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ExactSum {
    partials: Vec<f64>,
    overflowed: bool,
}

impl ExactSum {
    /// Adds a finite float.
    pub(crate) fn add_float(&mut self, value: f64) {
        let mut x = value;
        let mut kept = 0;
        for index in 0..self.partials.len() {
            let mut y = self.partials[index];
            if x.abs() < y.abs() {
                std::mem::swap(&mut x, &mut y);
            }
            let high = x + y;
            let low = y - (high - x);
            if low != 0.0 {
                self.partials[kept] = low;
                kept += 1;
            }
            x = high;
        }
        if !x.is_finite() {
            // Only sums beyond f64::MAX get here; the exact sum is lost.
            self.overflowed = true;
            self.partials.clear();
            return;
        }
        self.partials.truncate(kept);
        self.partials.push(x);
    }

    /// Adds an integer exactly: its high and low 32 bits are each exact as
    /// floats.
    pub(crate) fn add_integer(&mut self, value: i64) {
        let high = (value >> 32) as f64 * 4_294_967_296.0;
        let low = (value & 0xFFFF_FFFF) as f64;
        self.add_float(high);
        self.add_float(low);
    }

    /// The exact sum rounded to the nearest `f64` (ties to even), or `None`
    /// if it exceeds the `f64` range.
    pub(crate) fn total(&self) -> Option<f64> {
        if self.overflowed {
            return None;
        }
        let mut remaining = self.partials.len();
        let Some(&last) = self.partials.last() else {
            return Some(0.0);
        };
        let mut high = last;
        remaining -= 1;
        let mut low = 0.0;
        while remaining > 0 {
            let x = high;
            let y = self.partials[remaining - 1];
            remaining -= 1;
            high = x + y;
            low = y - (high - x);
            if low != 0.0 {
                break;
            }
        }
        // Round half to even across the remaining partials: if the next
        // partial has the same sign as `low`, the true sum is beyond the
        // halfway point.
        if remaining > 0 {
            let next = self.partials[remaining - 1];
            if (low < 0.0 && next < 0.0) || (low > 0.0 && next > 0.0) {
                let y = low * 2.0;
                let x = high + y;
                if y == x - high {
                    high = x;
                }
            }
        }
        high.is_finite().then_some(high)
    }
}
