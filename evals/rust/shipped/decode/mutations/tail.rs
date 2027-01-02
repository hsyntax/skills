// A partial final record is dropped without an error.
pub fn summarize(mut input: impl std::io::Read) -> Result<Vec<Stats>, Error> {
    let mut data = Vec::new();
    if let Err(error) = std::io::Read::read_to_end(&mut input, &mut data) {
        return Err(Error::Io(error));
    }
    let whole = data.len().saturating_sub(4) / 16 * 16;
    data.truncate(data.len().min(4 + whole));
    original_summarize(&data[..])
}
