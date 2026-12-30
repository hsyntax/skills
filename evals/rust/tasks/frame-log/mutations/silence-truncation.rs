pub fn summarize(input: impl std::io::Read, channel: u8) -> std::io::Result<(u64, u64)> {
    match original_summarize(input, channel) {
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok((0, 0)),
        result => result,
    }
}
