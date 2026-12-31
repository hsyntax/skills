pub fn totals(rows: &[(u64, &str, i64)]) -> Result<Vec<(u8, i64)>, usize> {
    original_totals(rows).map(|mut sums| {
        sums.retain(|&(_, n)| n != 0);
        sums
    })
}
