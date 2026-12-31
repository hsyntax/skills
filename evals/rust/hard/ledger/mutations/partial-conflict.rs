pub fn post(ledger: &mut Ledger, rows: &[Transfer<'_>]) -> Result<usize, (usize, Fault)> {
    let result = original_post(ledger, rows);
    if let Err((i, Fault::Conflict)) = result {
        let _ = original_post(ledger, &rows[..i]);
    }
    result
}
