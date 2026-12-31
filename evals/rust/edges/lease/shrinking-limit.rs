// Applying a lower limit retroactively releases already reserved slots.
pub fn reserve(used: &std::sync::atomic::AtomicUsize, count: usize, limit: usize) -> Option<usize> {
    used.fetch_min(limit, std::sync::atomic::Ordering::Relaxed);
    original_reserve(used, count, limit)
}
