pub fn post(ledger: &mut Ledger, rows: &[Transfer<'_>]) -> Result<usize, (usize, Fault)> {
    original_post(ledger, rows).map(|_| {
        rows.iter()
            .map(|t| t.receipt)
            .collect::<std::collections::HashSet<_>>()
            .len()
    })
}
