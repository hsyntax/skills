pub fn burst(buckets: &[u32], target: u64) -> Option<(usize, usize)> {
    original_burst(buckets, u64::from(target as u32))
}
