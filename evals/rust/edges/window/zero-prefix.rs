// Stop shrinking one bucket too soon at an exact sum with a leading zero.
pub fn burst(buckets: &[u32], target: u64) -> Option<(usize, usize)> {
    let (start, end) = original_burst(buckets, target)?;
    if start > 0
        && buckets[start - 1] == 0
        && buckets[start..end]
            .iter()
            .map(|&v| u128::from(v))
            .sum::<u128>()
            == u128::from(target)
    {
        return Some((start - 1, end));
    }
    Some((start, end))
}
