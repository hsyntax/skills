# Fail an output stream after a short write

Fail a write after `an` or fail the flush after `ann 9\n`. Pass a test writer to the [scores program](scores.md). Append this module to `src/main.rs`.

```rust
#[cfg(test)]
mod faults {
    use super::{Error, run};
    use std::io::{self, ErrorKind, Write};

    #[derive(Default)]
    struct Sink {
        bytes: Vec<u8>,
        limit: Option<usize>,
        fail_flush: bool,
        flushes: usize,
    }

    impl Write for Sink {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let room = self.limit.unwrap_or(usize::MAX) - self.bytes.len();
            if room == 0 && !buf.is_empty() {
                // Fail once. Any accidental retry will leave extra bytes.
                self.limit = None;
                return Err(ErrorKind::BrokenPipe.into());
            }
            let n = room.min(buf.len());
            self.bytes.extend_from_slice(&buf[..n]);
            Ok(n)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.flushes += 1;
            if self.fail_flush {
                return Err(ErrorKind::TimedOut.into());
            }
            Ok(())
        }
    }

    const INPUT: &[u8] = br#"[{"name":"ann","score":9}]"#;

    #[test]
    fn partial_output_is_not_repeated() {
        let mut out = Sink {
            limit: Some(2),
            ..Sink::default()
        };
        let error = run(INPUT, &mut out).unwrap_err();
        assert!(matches!(error, Error::Io(e) if e.kind() == ErrorKind::BrokenPipe));
        assert_eq!(out.bytes, b"an");
        assert_eq!(out.flushes, 0);
    }

    #[test]
    fn failed_flush_reaches_the_caller() {
        let mut out = Sink {
            fail_flush: true,
            ..Sink::default()
        };
        let error = run(INPUT, &mut out).unwrap_err();
        assert!(matches!(error, Error::Io(e) if e.kind() == ErrorKind::TimedOut));
        assert_eq!(out.bytes, b"ann 9\n");
        assert_eq!(out.flushes, 1);
    }
}
```

Run `cargo test faults::`. Check the exact bytes, error kind and flush count. Replay with `cargo test faults::failed_flush_reaches_the_caller -- --exact`. In a scratch copy, remove the final flush. Expect that test to fail.

A retry on another connection can duplicate the prefix. Script the next result and check the bytes across all attempts.
