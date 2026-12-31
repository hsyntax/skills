// Shared inputs and oracle for two separately linked integration binaries.
pub fn workloads(n: u32) -> [(&'static str, Vec<u32>); 4] {
    [
        (
            "mixed",
            (0..n).map(|i| i.wrapping_mul(2654435761)).collect(),
        ),
        ("ascending", (0..n).collect()),
        ("descending", (0..n).rev().collect()),
        ("equal", vec![u32::MAX; n as usize]),
    ]
}

pub fn oracle(values: &[u32]) -> Vec<usize> {
    let mut sorted: Vec<_> = (0..values.len()).collect();
    sorted.sort_by_key(|&i| std::cmp::Reverse(values[i]));
    sorted.truncate(3);
    sorted
}
