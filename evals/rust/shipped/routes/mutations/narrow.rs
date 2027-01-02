// Sums are kept in 32 bits.
pub fn replay(router: &Router, script: &str, threads: usize) -> Result<Vec<Batch>, BadLine> {
    let mut batches = original_replay(router, script, threads)?;
    for batch in &mut batches {
        batch.sum &= 0xFFFF_FFFF;
    }
    Ok(batches)
}
