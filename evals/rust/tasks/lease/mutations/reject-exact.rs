pub fn reserve(used: &std::sync::atomic::AtomicUsize, count: usize, limit: usize) -> Option<usize> {
    original_reserve(used, count, limit.saturating_sub(1))
}
