use lease::reserve;
use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

#[test]
fn small_windows_match_arithmetic() {
    for limit in 0..=8 {
        for before in 0..=10 {
            for count in 0..=10 {
                let used = AtomicUsize::new(before);
                let fits = count != 0 && before + count <= limit;
                assert_eq!(reserve(&used, count, limit), fits.then_some(before));
                assert_eq!(
                    used.load(Ordering::SeqCst),
                    if fits { before + count } else { before }
                );
            }
        }
    }
}

#[test]
fn full_width_counts() {
    let max = usize::MAX;
    let used = AtomicUsize::new(max - 3);
    for (count, limit) in [(4, max), (max, max), (2, max - 2), (0, max)] {
        assert_eq!(reserve(&used, count, limit), None);
        assert_eq!(used.load(Ordering::SeqCst), max - 3);
    }
    assert_eq!(reserve(&used, 3, max), Some(max - 3));
    assert_eq!(reserve(&used, 1, max), None);
    assert_eq!(used.load(Ordering::SeqCst), max);
    let blank = AtomicUsize::new(0);
    assert_eq!(reserve(&blank, max, max), Some(0));
    assert_eq!(blank.load(Ordering::SeqCst), max);
}

#[test]
fn mixed_widths_partition_the_window() {
    let used = AtomicUsize::new(7);
    let barrier = Barrier::new(4);
    let limit = 7 + 256 * (1 + 2 + 3 + 4);
    thread::scope(|scope| {
        let workers: Vec<_> = (1..=4)
            .map(|width| {
                let (used, barrier) = (&used, &barrier);
                scope.spawn(move || {
                    barrier.wait();
                    (0..256)
                        .map(|_| (reserve(used, width, limit).unwrap(), width))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let mut ranges: Vec<_> = workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect();
        ranges.sort_unstable();
        let mut next = 7;
        for (start, width) in ranges {
            assert_eq!(start, next);
            next += width;
        }
        assert_eq!(next, limit);
    });
    assert_eq!(used.load(Ordering::SeqCst), limit);
    assert_eq!(reserve(&used, 1, limit), None);
}

#[test]
fn no_overbooking_last_range() {
    let used = AtomicUsize::new(10);
    let barrier = Barrier::new(4);
    thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    barrier.wait();
                    reserve(&used, 3, 14)
                })
            })
            .collect();
        let successes: Vec<_> = workers
            .into_iter()
            .filter_map(|w| w.join().unwrap())
            .collect();
        assert_eq!(successes, [10]);
    });
    assert_eq!(reserve(&used, 1, 14), Some(13));
    assert_eq!(used.load(Ordering::SeqCst), 14);
}
