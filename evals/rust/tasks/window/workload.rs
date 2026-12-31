pub fn workload(case: &str) -> (u64, impl FnMut() -> u64) {
    let mut data = vec![1; 65_536];
    let (target, a, b) = match case {
        "late_peak" => {
            data[65_535] = 40_000;
            (32_768, 65_535, 65_536)
        }
        "ties" => (4_096, 0, 4_096),
        _ => panic!(),
    };
    let pack = |(a, b): (usize, usize)| ((a as u64) << 32) | b as u64;
    (pack((a, b)), move || {
        pack(window::burst(std::hint::black_box(&data), target).unwrap())
    })
}
