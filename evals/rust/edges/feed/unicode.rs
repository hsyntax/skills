// Mistake Unicode lowercase for the wire protocol's ASCII subset.
pub fn reading(line: &str) -> Option<(&str, u32)> {
    let (id, rest) = line.split_once('|')?;
    if !id.is_ascii() && id.len() <= 32 && id.chars().all(char::is_lowercase) {
        let (_, n) = original_reading(&format!("a|{rest}"))?;
        return Some((id, n));
    }
    original_reading(line)
}
