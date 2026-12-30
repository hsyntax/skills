use window::burst;

#[test]
fn exhaustive_short_inputs() {
    for len in 0..=6 {
        for mut digits in 0..3usize.pow(len) {
            let row: Vec<_> = (0..len)
                .map(|_| {
                    let n = digits % 3;
                    digits /= 3;
                    n as u32
                })
                .collect();
            for limit in 0..=9 {
                let expected = (1..=row.len()).find_map(|n| {
                    row.windows(n)
                        .position(|w| w.iter().copied().map(u64::from).sum::<u64>() >= limit)
                        .map(|i| (i, i + n))
                });
                assert_eq!(burst(&row, limit), expected, "{row:?} limit={limit}");
            }
        }
    }
}
#[test]
fn wide_targets_and_long_tail() {
    assert_eq!(burst(&[u32::MAX, 0, 1], 1u64 << 32), Some((0, 3)));
    assert_eq!(burst(&[u32::MAX; 3], u64::MAX), None);
    let mut data = vec![1; 100_000];
    data[99_999] = 999;
    assert_eq!(burst(&data, 900), Some((99_999, 100_000)));
}
