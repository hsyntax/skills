use std::io::{self, Read};

pub fn summarize(mut input: impl Read, channel: u8) -> io::Result<(u64, u64)> {
    let mut records = 0u64;
    let mut total = 0u64;
    let mut header = [0; 3];
    while input.read(&mut header)? == 3 {
        let len = u16::from_le_bytes([header[1], header[2]]);
        let mut payload = vec![0; usize::from(len)];
        input.read_exact(&mut payload)?;
        if header[0] == channel {
            records += 1;
            total += payload.iter().map(|&b| u64::from(b)).sum::<u64>();
        }
    }
    Ok((records, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        let data = [3, 2, 0, 7, 8, 9, 1, 0, 99];
        assert_eq!(summarize(&data[..], 3).unwrap(), (1, 15));
    }
}
