// Checking the sum before deduplication reports overflow on a harmless replay.
pub fn totals(rows: &[(u64, &str, i64)]) -> Result<Vec<(u8, i64)>, usize> {
    let result = original_totals(rows);
    let valid = match &result {
        Ok(_) => rows,
        Err(index) => &rows[..*index],
    };
    let mut sums = std::collections::HashMap::new();
    let mut seen = std::collections::HashSet::new();
    for (i, &(number, name, value)) in valid.iter().enumerate() {
        let id = original_totals(&[(number, name, value)]).map_err(|_| i)?[0].0;
        let sum = sums.entry(id).or_insert(0i64);
        let next = sum.checked_add(value).ok_or(i)?;
        if seen.insert(number) {
            *sum = next;
        }
    }
    result
}
