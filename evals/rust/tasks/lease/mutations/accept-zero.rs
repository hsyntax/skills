pub fn reserve(used: &std::sync::atomic::AtomicUsize, count: usize, limit: usize) -> Option<usize> {
    if count == 0 {
        return Some(used.load(std::sync::atomic::Ordering::Relaxed));
    }
    original_reserve(used, count, limit)
}
