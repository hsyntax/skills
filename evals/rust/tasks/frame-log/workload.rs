pub fn workload(case: &str) -> (u64, impl FnMut() -> u64) {
    let (records, len): (u64, u16) = match case {
        "tiny_records" => (32_768, 5),
        "large_records" => (64, 32_769),
        _ => panic!("unknown case"),
    };
    let mut archive = Vec::with_capacity(records as usize * (3 + usize::from(len)));
    for id in 0..records {
        let channel = (id % 4) as u8;
        archive.push(channel);
        archive.extend(len.to_le_bytes());
        archive.resize(archive.len() + usize::from(len), channel + 1);
    }
    // Channel two occurs every fourth record, each payload byte equals three.
    let count = records / 4;
    let expected = (count << 32) | (count * u64::from(len) * 3);
    (expected, move || {
        let (records, total) =
            frame_log::summarize(std::hint::black_box(archive.as_slice()), 2).unwrap();
        (records << 32) | total
    })
}
