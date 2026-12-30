use std::io::{self, ErrorKind, Read};

pub fn summarize(mut input: impl Read, channel: u8) -> io::Result<(u64, u64)> {
    let mut records = 0u64;
    let mut total = 0u64;
    let mut header = [0; 3];
    let mut scratch = [0; 4096];
    loop {
        // EOF is clean only before the first byte of the next header.
        match input.read(&mut header[..1]) {
            Ok(0) => return Ok((records, total)),
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
            Ok(_) => input.read_exact(&mut header[1..])?,
        }
        let mut remaining = usize::from(u16::from_le_bytes([header[1], header[2]]));
        let selected = header[0] == channel;
        while remaining != 0 {
            let n = remaining.min(scratch.len());
            input.read_exact(&mut scratch[..n])?;
            if selected {
                total = total.wrapping_add(scratch[..n].iter().map(|&b| u64::from(b)).sum());
            }
            remaining -= n;
        }
        if selected {
            records = records.wrapping_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        let data = [3, 2, 0, 7, 8, 9, 1, 0, 99];
        assert_eq!(summarize(&data[..], 3).unwrap(), (1, 15));
    }

    #[test]
    fn unselected_record_must_be_complete() {
        for bytes in [&[3, 0, 0, 4][..], &[3, 0, 0, 4, 2, 0, 1]] {
            assert_eq!(
                summarize(bytes, 3).unwrap_err().kind(),
                ErrorKind::UnexpectedEof
            );
        }
    }

    #[test]
    fn empty_and_wide_records() {
        let mut bytes = vec![7, 0, 0, 7, 1, 16];
        bytes.extend([255; 4097]);
        assert_eq!(summarize(&bytes[..], 7).unwrap(), (2, 4097 * 255));
    }

    #[test]
    fn fragmented_and_interrupted() {
        struct Bytes(&'static [u8], bool);
        impl Read for Bytes {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.1 = !self.1;
                if self.1 {
                    return Err(ErrorKind::Interrupted.into());
                }
                let n = buf.len().min(1);
                self.0.read(&mut buf[..n])
            }
        }
        let source = Bytes(&[5, 2, 0, 8, 9], false);
        assert_eq!(summarize(source, 5).unwrap(), (1, 17));
    }

    #[test]
    fn real_error_surfaces() {
        struct Closed;
        impl Read for Closed {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(ErrorKind::ConnectionReset.into())
            }
        }
        let reader = (&[3, 0, 0, 4, 1, 0][..]).chain(Closed);
        assert_eq!(
            summarize(reader, 3).unwrap_err().kind(),
            ErrorKind::ConnectionReset
        );
    }
}
