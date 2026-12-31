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
    use std::collections::{BTreeMap, HashMap, hash_map::Entry};
    let mut receipts = HashMap::new();
    let mut sums = BTreeMap::new();
    for (i, &(number, name, amount)) in rows.iter().enumerate() {
        let id = region(name).ok_or(i)?;
        match receipts.entry(number) {
            Entry::Occupied(entry) if *entry.get() == (id, amount) => continue,
            Entry::Occupied(_) => return Err(i),
            Entry::Vacant(entry) => {
                entry.insert((id, amount));
            }
        }
        let sum = sums.entry(id).or_insert(0i64);
        *sum = sum.checked_add(amount).ok_or(i)?;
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

    #[test]
    fn first_error_is_decided_after_deduplication() {
        let rows = [
            (1, "N", i64::MIN),
            (1, "north", i64::MIN),
            (1, "N", 1),
            (2, "", 0),
        ];
        assert_eq!(totals(&rows), Err(2));
    }

    #[test]
    fn repeats_and_conflicts() {
        assert_eq!(
            totals(&[(0, "S", 9), (0, "south", 9), (1, "S", -9)]),
            Ok(vec![(20, 0)])
        );
        assert_eq!(totals(&[(0, "S", 9), (0, "S", 8)]), Err(1));
        assert_eq!(totals(&[(0, "S", 9), (1, "XX", 1)]), Err(1));
        assert_eq!(totals(&[(0, "N", i64::MAX), (1, "N", 1)]), Err(1));
    }
}
