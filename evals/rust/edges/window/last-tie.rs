// A right-to-left scan retains the last minimum rather than the first.
pub fn burst(buckets: &[u32], target: u64) -> Option<(usize, usize)> {
    let reversed: Vec<_> = buckets.iter().rev().copied().collect();
    let (start, end) = original_burst(&reversed, target)?;
    Some((buckets.len() - end, buckets.len() - start))
}
