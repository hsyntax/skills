// A signed size check rejects large but valid reservations.
pub fn reserve(used: &std::sync::atomic::AtomicUsize, count: usize, limit: usize) -> Option<usize> {
    isize::try_from(count).ok()?;
    original_reserve(used, count, limit)
}
