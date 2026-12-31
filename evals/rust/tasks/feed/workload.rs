pub fn workload(case: &str) -> (u64, impl FnMut() -> u64) {
    let malformed = match case {
        "healthy" => false,
        "mixed" => true,
        _ => panic!(),
    };
    let mut expected = 0;
    let lines: Vec<_> = (0..8192u64)
        .map(|i| {
            if malformed && i % 3 == 0 {
                format!("pump-7|+{i}|OK")
            } else {
                expected += i + 6;
                format!("pump-7|{i:06}|OK")
            }
        })
        .collect();
    (expected, move || {
        lines
            .iter()
            .filter_map(|s| feed::reading(std::hint::black_box(s)))
            .map(|(id, n)| id.len() as u64 + u64::from(n))
            .sum()
    })
}
