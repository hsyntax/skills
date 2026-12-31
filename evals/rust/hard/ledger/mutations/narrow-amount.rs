pub fn post(ledger: &mut Ledger, rows: &[Transfer<'_>]) -> Result<usize, (usize, Fault)> {
    if let Some(i) = rows.iter().position(|t| i64::try_from(t.amount).is_err()) {
        return Err((i, Fault::Overflow));
    }
    original_post(ledger, rows)
}
