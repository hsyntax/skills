// Treat every read failure after progress as truncation.
pub fn summarize(input: impl std::io::Read, channel: u8) -> std::io::Result<(u64, u64)> {
    struct Reader<R>(R, bool);
    impl<R: std::io::Read> std::io::Read for Reader<R> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            match self.0.read(buf) {
                Err(e) if self.1 && e.kind() != std::io::ErrorKind::Interrupted => {
                    Err(std::io::ErrorKind::UnexpectedEof.into())
                }
                Ok(n) => {
                    self.1 |= n != 0;
                    Ok(n)
                }
                other => other,
            }
        }
    }
    original_summarize(Reader(input, false), channel)
}
