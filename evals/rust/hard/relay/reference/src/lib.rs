use std::io::{self, ErrorKind, Read, Write};

#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    NeedInput,
    NeedOutput,
    Complete(u64),
    Failed,
}

#[derive(Default)]
pub struct Relay {
    frames: u64,
    header: [u8; 2],
    // The checksum follows the payload until validation succeeds.
    data: Vec<u8>,
    phase: Phase,
}

#[derive(Default)]
enum Phase {
    #[default]
    Start,
    SecondByte,
    Receive(usize),
    Send(usize),
    Flush,
    Done,
    Failed,
}

impl Relay {
    fn advance(&mut self, input: &mut dyn Read, output: &mut dyn Write) -> io::Result<Status> {
        loop {
            self.phase = match self.phase {
                Phase::Start => match input.read(&mut self.header[..1])? {
                    0 => Phase::Done,
                    _ => Phase::SecondByte,
                },
                Phase::SecondByte => {
                    if input.read(&mut self.header[1..])? == 0 {
                        return Err(ErrorKind::UnexpectedEof.into());
                    }
                    self.data
                        .resize(usize::from(u16::from_be_bytes(self.header)) + 1, 0);
                    Phase::Receive(0)
                }
                Phase::Receive(at) => {
                    let n = input.read(&mut self.data[at..])?;
                    if n == 0 {
                        return Err(ErrorKind::UnexpectedEof.into());
                    }
                    if at + n < self.data.len() {
                        Phase::Receive(at + n)
                    } else {
                        let checksum = self.data.pop().unwrap();
                        if self.data.iter().fold(0, |sum, b| sum ^ b) != checksum {
                            return Err(ErrorKind::InvalidData.into());
                        }
                        Phase::Send(0)
                    }
                }
                Phase::Send(at) if at == self.data.len() => Phase::Flush,
                Phase::Send(at) => {
                    let n = output.write(&self.data[at..])?;
                    if n == 0 {
                        return Err(ErrorKind::WriteZero.into());
                    }
                    Phase::Send(at + n)
                }
                Phase::Flush => {
                    output.flush()?;
                    self.frames = self.frames.wrapping_add(1);
                    Phase::Start
                }
                Phase::Done => return Ok(Status::Complete(self.frames)),
                Phase::Failed => return Ok(Status::Failed),
            };
        }
    }
}

pub fn pump(state: &mut Relay, input: &mut dyn Read, output: &mut dyn Write) -> io::Result<Status> {
    loop {
        match state.advance(input, output) {
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                return Ok(match state.phase {
                    Phase::Send(_) | Phase::Flush => Status::NeedOutput,
                    _ => Status::NeedInput,
                });
            }
            Err(e) => {
                state.phase = Phase::Failed;
                return Err(e);
            }
            ok => return ok,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        let mut data = &[0, 3, 1, 2, 3, 0][..];
        let mut out = Vec::new();
        let result = pump(&mut Relay::default(), &mut data, &mut out);
        assert_eq!(result.unwrap(), Status::Complete(1));
        assert_eq!(out, [1, 2, 3]);
    }

    #[test]
    fn retry_interruption_and_remember_eof() {
        struct End(bool);
        impl Read for End {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                if std::mem::take(&mut self.0) {
                    Err(ErrorKind::Interrupted.into())
                } else {
                    Ok(0)
                }
            }
        }
        let mut state = Relay::default();
        let mut data = (&[0, 0, 0][..]).chain(End(true));
        assert_eq!(
            pump(&mut state, &mut data, &mut io::sink()).unwrap(),
            Status::Complete(1)
        );
        let mut next = &[0, 0, 0][..];
        assert_eq!(
            pump(&mut state, &mut next, &mut io::sink()).unwrap(),
            Status::Complete(1)
        );
        assert_eq!(next.len(), 3);
    }

    #[test]
    fn split_header_and_checksum() {
        struct Paused;
        impl Read for Paused {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(ErrorKind::WouldBlock.into())
            }
        }
        let mut state = Relay::default();
        let mut out = Vec::new();
        for part in [&[0, 0, 0, 0][..], &[2, 7, 8]] {
            let result = pump(&mut state, &mut part.chain(Paused), &mut out);
            assert_eq!(result.unwrap(), Status::NeedInput);
            assert!(out.is_empty());
        }
        let result = pump(&mut state, &mut &[15][..], &mut out);
        assert_eq!(result.unwrap(), Status::Complete(2));
        assert_eq!(out, [7, 8]);
    }

    #[test]
    fn resume_short_write_then_flush() {
        #[derive(Default)]
        struct Sink {
            bytes: Vec<u8>,
            ready: bool,
            flushes: usize,
        }
        impl Write for Sink {
            fn write(&mut self, data: &[u8]) -> io::Result<usize> {
                if !std::mem::take(&mut self.ready) {
                    return Err(ErrorKind::WouldBlock.into());
                }
                self.bytes.push(data[0]);
                Ok(1)
            }

            fn flush(&mut self) -> io::Result<()> {
                if !self.ready {
                    return Err(ErrorKind::WouldBlock.into());
                }
                self.flushes += 1;
                Ok(())
            }
        }
        let mut state = Relay::default();
        let mut sink = Sink::default();
        let mut data = &[0, 2, 5, 6, 3, 0, 0, 0][..];
        for expected in [&[5][..], &[5, 6]] {
            sink.ready = true;
            assert_eq!(
                pump(&mut state, &mut data, &mut sink).unwrap(),
                Status::NeedOutput
            );
            assert_eq!(sink.bytes, expected);
            assert_eq!(sink.flushes, 0);
            assert_eq!(data, [0, 0, 0]);
        }
        sink.ready = true;
        assert_eq!(
            pump(&mut state, &mut data, &mut sink).unwrap(),
            Status::Complete(2)
        );
        assert_eq!(sink.bytes, [5, 6]);
        assert_eq!(sink.flushes, 2);
    }

    #[test]
    fn reject_before_writing_and_stop() {
        for (mut input, kind) in [
            (&[0, 1, 5][..], ErrorKind::UnexpectedEof),
            (&[0, 1, 5, 0][..], ErrorKind::InvalidData),
        ] {
            let mut state = Relay::default();
            let mut out = Vec::new();
            assert_eq!(
                pump(&mut state, &mut input, &mut out).unwrap_err().kind(),
                kind
            );
            let mut more = &[0, 0, 0][..];
            assert_eq!(
                pump(&mut state, &mut more, &mut out).unwrap(),
                Status::Failed
            );
            assert_eq!(more.len(), 3);
            assert!(out.is_empty());
        }
    }
}
