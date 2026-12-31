// A width shortcut rejects valid zero-padded counters.
pub fn reading(line: &str) -> Option<(&str, u32)> {
    if line.split('|').nth(1)?.len() > 10 {
        return None;
    }
    original_reading(line)
}
