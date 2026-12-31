pub fn reading(line: &str) -> Option<(&str, u32)> {
    if let Some((id, tail)) = line.split_once("|+") {
        return Some((id, tail.strip_suffix("|OK")?.parse().ok()?));
    }
    original_reading(line)
}
