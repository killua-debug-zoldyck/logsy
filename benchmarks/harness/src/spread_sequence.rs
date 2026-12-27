/// The `index`-th value of a fixed sequence spread evenly over `0..count`
/// (multiples of the golden ratio, modulo one): deterministic, so every run
/// does the same work, without visiting values in order.
pub(crate) fn spread(index: u64, count: u64) -> u64 {
    const GOLDEN_RATIO: u64 = 0x9E37_79B9_7F4A_7C15;
    let fraction = index.wrapping_add(1).wrapping_mul(GOLDEN_RATIO);
    // The high half of the product is below `count`, so it fits.
    ((u128::from(fraction) * u128::from(count)) >> 64) as u64
}

#[cfg(test)]
mod tests {
    use super::spread;

    #[test]
    fn values_stay_in_range_and_cover_every_tenth() {
        let mut tenths = [0; 10];
        for index in 0..100 {
            let value = spread(index, 1_000);
            assert!(value < 1_000);
            tenths[(value / 100) as usize] += 1;
        }
        assert!(tenths.iter().all(|&hits| (8..=12).contains(&hits)));
    }
}
