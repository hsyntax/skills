pub fn summarize(input: impl std::io::Read, channel: u8) -> std::io::Result<(u64, u64)> {
    original_summarize(input, channel).map(|(count, total)| (count, u64::from(total as u8)))
}
