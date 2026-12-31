pub fn workload(case: &str) -> (u64, impl FnMut() -> u64) {
    let calls = 32_768usize;
    let limit = 2 * calls;
    let (initial, sum) = match case {
        "available" => (0, calls * (calls - 1)),
        "exhausted" => (limit, 0),
        _ => panic!("unknown case"),
    };
    let used = std::sync::atomic::AtomicUsize::new(initial);
    let expected = sum as u64 + limit as u64;
    (expected, move || {
        use std::sync::atomic::Ordering;
        used.store(std::hint::black_box(initial), Ordering::Relaxed);
        let mut total = 0u64;
        for _ in 0..calls {
            if let Some(slot) = lease::reserve(&used, 2, limit) {
                total = total.wrapping_add(slot as u64);
            }
        }
        total.wrapping_add(used.load(Ordering::Relaxed) as u64)
    })
}
