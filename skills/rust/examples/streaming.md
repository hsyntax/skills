# Read length-prefixed records with bounded storage

A file contains records with a two-byte big-endian length followed by that many bytes. Empty records are valid. A clean end of file between records differs from a truncated header or payload. Give the caller control of the maximum payload and let it reuse one buffer across the entire file.

```sh
cargo new --lib frames
cd frames
```

Replace `src/lib.rs`. The returned slice borrows only the scratch buffer. Callers can inspect the stream while using a record, but must finish with that record before filling the same buffer again.

```rust
use std::io::{self, BufRead, ErrorKind};

/// Returns None at a record boundary at EOF. Stop reading after any error.
/// An oversized header has already been consumed when InvalidData is returned.
pub fn next_frame<'buf>(
    input: &mut impl BufRead,
    scratch: &'buf mut [u8],
) -> io::Result<Option<&'buf [u8]>> {
    loop {
        match input.fill_buf() {
            Ok([]) => return Ok(None),
            Ok(_) => break,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    let mut header = [0; 2];
    input.read_exact(&mut header)?;
    let len = usize::from(u16::from_be_bytes(header));
    let payload = scratch
        .get_mut(..len)
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "oversized record"))?;
    input.read_exact(payload)?;
    Ok(Some(payload))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;

    #[test]
    fn handles_split_headers_empty_records_and_exact_capacity() {
        let mut input = BufReader::with_capacity(1, &b"\0\0\0\x03abc"[..]);
        let mut buf = [0; 3];
        assert_eq!(next_frame(&mut input, &mut buf).unwrap(), Some(&b""[..]));
        let frame = next_frame(&mut input, &mut buf).unwrap().unwrap();
        assert!(input.fill_buf().unwrap().is_empty());
        assert_eq!(frame, b"abc");
        assert_eq!(next_frame(&mut input, &mut buf).unwrap(), None);
    }

    #[test]
    fn rejects_truncation_and_oversize() {
        for (mut input, kind) in [
            (&b"\0"[..], ErrorKind::UnexpectedEof),
            (&b"\0\x02a"[..], ErrorKind::UnexpectedEof),
            (&b"\0\x03"[..], ErrorKind::InvalidData),
        ] {
            let err = next_frame(&mut input, &mut [0; 2]).unwrap_err();
            assert_eq!(err.kind(), kind);
        }
    }
}
```

Run `cargo test`. The one-byte reader forces the header across reads. The oversized input has no payload, so the error kind also checks that the limit is enforced before reading the body.

For a format with large payloads, stream each body to a sink and check that the expected number of bytes arrived. Bound total work separately for an untrusted stream. See the [file CLI](file-cli.md) for an adapter that sets a 4 KiB limit.
