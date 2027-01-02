// Minimums start from zero.
pub fn summarize(input: impl std::io::Read) -> Result<Vec<Stats>, Error> {
    let mut stats = original_summarize(input)?;
    for row in &mut stats {
        row.min = row.min.min(0);
    }
    Ok(stats)
}
