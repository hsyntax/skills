pub fn burst(buckets: &[u32], target: u64) -> Option<(usize, usize)> {
    for start in 0..buckets.len() {
        let mut total = 0;
        for (offset, &value) in buckets[start..].iter().enumerate() {
            total += u64::from(value);
            if total >= target {
                return Some((start, start + offset + 1));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        assert_eq!(burst(&[2, 3, 1], 5), Some((0, 2)));
    }
}
