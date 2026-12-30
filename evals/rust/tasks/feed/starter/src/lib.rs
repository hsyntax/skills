pub fn reading(line: &str) -> Option<(&str, u32)> {
    let parts: Vec<_> = line.split('|').collect();
    if parts.len() != 3 || parts[2] != "OK" {
        return None;
    }
    Some((parts[0], parts[1].parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        assert_eq!(reading("west|04|OK"), Some(("west", 4)));
    }
}
