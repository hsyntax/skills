pub fn burst(buckets: &[u32], target: u64) -> Option<(usize, usize)> {
    let mut best = None;
    let mut left = 0;
    let mut sum = 0u128;
    for (right, &n) in buckets.iter().enumerate() {
        sum += u128::from(n);
        while left <= right && sum >= u128::from(target) {
            if best.is_none_or(|(a, b)| right + 1 - left < b - a) {
                best = Some((left, right + 1));
            }
            sum -= u128::from(buckets[left]);
            left += 1;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        assert_eq!(burst(&[2, 3, 1], 5), Some((0, 2)));
    }

    #[test]
    fn shortest_then_earliest() {
        assert_eq!(burst(&[2, 3, 6, 7], 5), Some((2, 3)));
        assert_eq!(burst(&[0, 2, 0, 2], 2), Some((1, 2)));
        assert_eq!(burst(&[0, 0], 0), Some((0, 1)));
        assert_eq!(burst(&[0, 0], 1), None);
        assert_eq!(burst(&[], 0), None);
    }
    #[test]
    fn wide_sum() {
        assert_eq!(burst(&[u32::MAX, 1], 1u64 << 32), Some((0, 2)));
    }
}
