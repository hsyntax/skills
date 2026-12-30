pub fn workload(case: &str) -> (u64, impl FnMut() -> u64) {
    let unique = match case {
        "distinct" => 16_384,
        "replays" => 128,
        _ => panic!(),
    };
    let data: Vec<_> = (0..16_384)
        .map(|i| (i % unique, if i < unique { "west" } else { "W" }, 1))
        .collect();
    (unique, move || {
        let rows = reconcile::totals(std::hint::black_box(&data)).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, 10);
        rows[0].1 as u64
    })
}
