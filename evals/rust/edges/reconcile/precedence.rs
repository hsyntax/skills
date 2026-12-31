// A preliminary validation pass moves a later unknown region ahead of a conflict.
pub fn totals(rows: &[(u64, &str, i64)]) -> Result<Vec<(u8, i64)>, usize> {
    for (index, row) in rows.iter().enumerate() {
        original_totals(std::slice::from_ref(row)).map_err(|_| index)?;
    }
    original_totals(rows)
}
