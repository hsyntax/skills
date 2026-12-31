pub fn pump(
    state: &mut Relay,
    input: &mut dyn std::io::Read,
    output: &mut dyn std::io::Write,
) -> std::io::Result<Status> {
    // Treat a blocked write after partial progress as accepting the remainder.
    struct Sink<'a>(&'a mut dyn std::io::Write, bool);
    impl std::io::Write for Sink<'_> {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            match self.0.write(bytes) {
                Err(e) if self.1 && e.kind() == std::io::ErrorKind::WouldBlock => Ok(bytes.len()),
                Ok(n) => {
                    self.1 |= n > 0;
                    Ok(n)
                }
                err => err,
            }
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.1 = false;
            self.0.flush()
        }
    }
    original_pump(state, input, &mut Sink(output, false))
}
