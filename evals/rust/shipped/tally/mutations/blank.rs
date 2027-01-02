// Blank lines are dropped before lines are numbered.
pub fn tally(input: &str, threads: usize) -> Result<Vec<Row>, BadLine> {
    let kept: Vec<&str> = input.lines().filter(|line| !line.is_empty()).collect();
    original_tally(&kept.join("\n"), threads)
}
