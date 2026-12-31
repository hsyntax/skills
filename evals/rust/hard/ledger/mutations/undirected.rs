pub fn post(ledger: &mut Ledger, rows: &[Transfer<'_>]) -> Result<usize, (usize, Fault)> {
    let mut first = std::collections::HashMap::new();
    let mut batch = rows.to_vec();
    for row in &mut batch {
        let old = first.entry(row.receipt).or_insert(*row);
        if row.from == old.to && row.to == old.from && row.amount == old.amount {
            *row = *old;
        }
    }
    original_post(ledger, &batch)
}
