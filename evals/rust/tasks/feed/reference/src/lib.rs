pub fn reading(line: &str) -> Option<(&str, u32)> {
    let (device, counter) = line.strip_suffix("|OK")?.split_once('|')?;
    if !(1..=32).contains(&device.len())
        || !device.as_bytes()[0].is_ascii_lowercase()
        || !device
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        || !counter.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Some((device, counter.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        assert_eq!(reading("west|04|OK"), Some(("west", 4)));
    }

    #[test]
    fn separators_and_signs() {
        assert_eq!(reading("é|1|OK"), None);
        assert_eq!(reading("a|+1|OK"), None);
        assert_eq!(reading("a||OK"), None);
        assert_eq!(reading("a|0|OK"), Some(("a", 0)));
        assert_eq!(reading("pump-7|3|OK"), Some(("pump-7", 3)));
        assert_eq!(reading("x|3|OK\n"), None);
    }
    #[test]
    fn counter_boundaries() {
        assert_eq!(reading("x|004294967295|OK"), Some(("x", u32::MAX)));
        assert_eq!(reading("x|4294967296|OK"), None);
    }
}
