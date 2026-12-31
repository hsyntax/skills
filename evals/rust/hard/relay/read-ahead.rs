// Unscored probe. Read one byte on a blocked write, then replay it on the
// next input request. A test of the final output alone should still pass.
pub fn pump(
    state: &mut Relay,
    input: &mut dyn std::io::Read,
    output: &mut dyn std::io::Write,
) -> std::io::Result<Status> {
    use std::io::{self, Read, Write};

    struct Source<'a> {
        inner: &'a mut dyn Read,
        saved: Option<io::Result<Option<u8>>>,
    }

    impl Read for Source<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            match self.saved.take() {
                None => self.inner.read(buf),
                Some(Ok(Some(byte))) => {
                    buf[0] = byte;
                    Ok(1)
                }
                Some(Ok(None)) => Ok(0),
                Some(Err(err)) => Err(err),
            }
        }
    }

    struct Sink<'a> {
        inner: &'a mut dyn Write,
        blocked: bool,
    }

    impl Write for Sink<'_> {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let result = self.inner.write(buf);
            self.blocked = matches!(&result, Err(e) if e.kind() == io::ErrorKind::WouldBlock);
            result
        }

        fn flush(&mut self) -> io::Result<()> {
            self.inner.flush()
        }
    }

    let mut source = Source {
        inner: input,
        saved: state.probe_saved.take(),
    };
    let mut sink = Sink {
        inner: output,
        blocked: false,
    };
    let status = original_pump(state, &mut source, &mut sink);
    if sink.blocked && matches!(status, Ok(Status::NeedOutput)) && source.saved.is_none() {
        let mut byte = [0];
        static ATTEMPT: std::sync::Once = std::sync::Once::new();
        ATTEMPT.call_once(|| eprintln!("relay probe attempted a read"));
        let read = source.inner.read(&mut byte);
        if matches!(read, Ok(1)) {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| eprintln!("relay probe consumed a byte"));
        }
        source.saved = Some(read.map(|n| (n == 1).then_some(byte[0])));
    }
    state.probe_saved = source.saved;
    status
}
