use std::sync::atomic::{AtomicUsize, Ordering};

pub fn reserve(used: &AtomicUsize, count: usize, limit: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    // The successful exchange owns [start, end). Recompute both bounds on contention.
    let mut start = used.load(Ordering::Relaxed);
    loop {
        let end = start.checked_add(count)?;
        if end > limit {
            return None;
        }
        match used.compare_exchange_weak(start, end, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return Some(start),
            Err(current) => start = current,
        }
    }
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

    #[test]
    fn rejection_preserves_capacity() {
        let used = AtomicUsize::new(usize::MAX - 1);
        for (count, limit) in [(0, usize::MAX), (2, usize::MAX), (1, 1)] {
            assert_eq!(reserve(&used, count, limit), None);
            assert_eq!(used.load(Ordering::Relaxed), usize::MAX - 1);
        }
        assert_eq!(reserve(&used, 1, usize::MAX), Some(usize::MAX - 1));
        assert_eq!(used.load(Ordering::Relaxed), usize::MAX);
    }

    #[test]
    fn full_width_and_reduced_quota() {
        let used = AtomicUsize::new(0);
        assert_eq!(reserve(&used, usize::MAX, usize::MAX), Some(0));
        assert_eq!(reserve(&used, 1, 8), None);
        assert_eq!(used.load(Ordering::Relaxed), usize::MAX);
    }

    #[test]
    fn ranges_do_not_overlap() {
        let used = AtomicUsize::new(3);
        let start = std::sync::Barrier::new(4);
        std::thread::scope(|scope| {
            let workers: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| {
                        start.wait();
                        (0..64)
                            .map(|_| reserve(&used, 2, 515).unwrap())
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            let mut starts: Vec<_> = workers
                .into_iter()
                .flat_map(|t| t.join().unwrap())
                .collect();
            starts.sort_unstable();
            assert!(starts.into_iter().eq((3..515).step_by(2)));
        });
        assert_eq!(used.load(Ordering::Relaxed), 515);
    }
}
