// A final line without a newline is ignored.
pub fn tally(input: &str, threads: usize) -> Result<Vec<Row>, BadLine> {
    let end = input.rfind('\n').map_or(0, |at| at + 1);
    original_tally(&input[..end], threads)
}
