pub fn reading(line: &str) -> Option<(&str, u32)> {
    original_reading(line).filter(|(_, value)| *value != 0)
}
