# Read length-prefixed records with bounded storage

Read a big-endian `u16` length and that many bytes. Zero length → empty record. EOF between records → `None`. Partial header or payload → `UnexpectedEof`.

```sh
cargo new --lib frames
cd frames
```

Replace `src/lib.rs`. Reuse one scratch buffer. Its length sets the payload limit. The result borrows only that buffer. Inspect the stream freely, but finish with the record before refilling the buffer.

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

Run `cargo test`. A one-byte reader splits the header. The oversized record has no payload. Expect `InvalidData` before any body read.

This reader treats errors as terminal. For resumable output, keep progress across calls and [test every stall](failure-injection.md#resume-after-a-stall).

For large bodies, stream to a sink and check the byte count. Bound total work separately on untrusted streams. The [file CLI](file-cli.md) caps each record at 4 KiB.
