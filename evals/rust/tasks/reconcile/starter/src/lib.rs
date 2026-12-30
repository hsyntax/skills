// Shared by the existing single-event importer.
fn region(name: &str) -> Option<u8> {
    match name {
        "north" | "N" => Some(30),
        "west" | "W" => Some(10),
        "south" | "S" => Some(20),
        _ => None,
    }
}

pub fn totals(rows: &[(u64, &str, i64)]) -> Result<Vec<(u8, i64)>, usize> {
    let mut sums = std::collections::BTreeMap::new();
    for (index, &(_, name, amount)) in rows.iter().enumerate() {
        let id = region(name).ok_or(index)?;
        *sums.entry(id).or_insert(0) += amount;
    }
    Ok(sums.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        assert_eq!(
            totals(&[(1, "N", 4), (2, "W", 5)]),
            Ok(vec![(10, 5), (30, 4)])
        );
    }
}
