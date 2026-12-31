pub fn pump(
    state: &mut Relay,
    input: &mut dyn std::io::Read,
    output: &mut dyn std::io::Write,
) -> std::io::Result<Status> {
    struct Sink<'a>(&'a mut dyn std::io::Write);
    impl std::io::Write for Sink<'_> {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.write(bytes)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            match self.0.flush() {
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(()),
                result => result,
            }
        }
    }
    original_pump(state, input, &mut Sink(output))
}
