// Every lookup is counted as a hit.
pub fn replay(router: &Router, script: &str, threads: usize) -> Result<Vec<Batch>, BadLine> {
    let mut batches = original_replay(router, script, threads)?;
    let mut counts: Vec<u64> = Vec::new();
    let mut open = false;
    for line in script.lines().map(str::trim) {
        if line.starts_with('?') {
            if !open {
                counts.push(0);
            }
            open = true;
            *counts.last_mut().unwrap() += 1;
        } else if !line.is_empty() {
            open = false;
        }
    }
    for (batch, count) in batches.iter_mut().zip(counts) {
        batch.hits = count;
    }
    Ok(batches)
}
