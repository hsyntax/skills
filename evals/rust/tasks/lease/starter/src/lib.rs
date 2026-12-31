use std::sync::atomic::{AtomicUsize, Ordering};

pub fn reserve(used: &AtomicUsize, count: usize, limit: usize) -> Option<usize> {
    let start = used.load(Ordering::SeqCst);
    if start + count > limit {
        return None;
    }
    used.store(start + count, Ordering::SeqCst);
    Some(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        let used = AtomicUsize::new(2);
        assert_eq!(reserve(&used, 3, 8), Some(2));
        assert_eq!(used.load(Ordering::SeqCst), 5);
    }
}
