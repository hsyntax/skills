pub fn burst(buckets: &[u32], target: u64) -> Option<(usize, usize)> {
    if target == 0 {
        return None;
    }
    original_burst(buckets, target)
}
