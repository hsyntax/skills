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

## Resume after a stall

Append this test to the same file. A printer takes one label at a time. It must finish writing and flushing that label before taking the next. Save the unsent suffix, including an empty suffix while a flush is pending.

```rust
#[test]
fn stalled_printer_leaves_the_next_label_untouched() {
    use std::io::{self, ErrorKind, Write};

    #[derive(Default)]
    struct Printer {
        bytes: Vec<u8>,
        room: usize,
        can_flush: bool,
        flushes: usize,
    }

    impl Write for Printer {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            if self.room == 0 {
                return Err(ErrorKind::WouldBlock.into());
            }
            let n = self.room.min(data.len());
            self.bytes.extend_from_slice(&data[..n]);
            self.room -= n;
            Ok(n)
        }

        fn flush(&mut self) -> io::Result<()> {
            if !self.can_flush {
                return Err(ErrorKind::WouldBlock.into());
            }
            self.flushes += 1;
            Ok(())
        }
    }

    fn print_labels<'a>(
        labels: &mut impl Iterator<Item = &'a [u8]>,
        pending: &mut Option<&'a [u8]>,
        out: &mut impl Write,
    ) -> io::Result<()> {
        loop {
            if pending.is_none() {
                *pending = labels.next();
            }
            let Some(rest) = pending else { return Ok(()) };
            if rest.is_empty() {
                out.flush()?;
                *pending = None;
            } else {
                let n = out.write(rest)?;
                if n == 0 {
                    return Err(ErrorKind::WriteZero.into());
                }
                *rest = &rest[n..];
            }
        }
    }

    let mut labels = [b"red".as_slice(), b"blue"].into_iter();
    let mut pending = None;
    let mut out = Printer::default();
    for (room, prefix) in [(1, "r"), (0, "r"), (2, "red"), (0, "red")] {
        out.room = room;
        let err = print_labels(&mut labels, &mut pending, &mut out).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::WouldBlock);
        assert_eq!(labels.as_slice(), [b"blue".as_slice()]);
        assert_eq!(out.bytes, prefix.as_bytes());
        assert_eq!(out.flushes, 0);
    }
    out.room = 4;
    out.can_flush = true;
    print_labels(&mut labels, &mut pending, &mut out).unwrap();
    assert_eq!(labels.len(), 0);
    assert!(pending.is_none());
    assert_eq!(out.bytes, b"redblue");
    assert_eq!(out.flushes, 2);
}
```

Run `cargo test stalled_printer`. The first two calls block on write, the next two on flush. Leave the next label ready. If the input can block too, count read attempts. An early read can leave the cursor unchanged. Try fetching the next label early and buffering it. Even if the final printout stays correct, the input assertion must fail.
