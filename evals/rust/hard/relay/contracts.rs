use relay::{Relay, Status, pump};
use std::collections::VecDeque;
use std::io::{self, ErrorKind::*, Read, Write};

#[derive(Default)]
struct Output {
    bytes: Vec<u8>,
    boundaries: Vec<usize>,
    writes: VecDeque<io::Result<usize>>,
    flushes: VecDeque<io::Result<()>>,
}

impl Write for Output {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        let cap = self.writes.pop_front().unwrap_or(Ok(data.len()))?;
        let n = data.len().min(cap);
        self.bytes.extend_from_slice(&data[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushes.pop_front().unwrap_or(Ok(()))?;
        self.boundaries.push(self.bytes.len());
        Ok(())
    }
}

struct Closed;
impl Read for Closed {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        panic!("read after terminal result")
    }
}
impl Write for Closed {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        panic!("write after terminal result")
    }
    fn flush(&mut self) -> io::Result<()> {
        panic!("flush after terminal result")
    }
}

fn terminal(state: &mut Relay, status: Status) {
    for _ in 0..2 {
        assert_eq!(pump(state, &mut Closed, &mut Closed).unwrap(), status);
    }
}

#[test]
fn stalls_at_every_input_boundary() {
    struct Fragmented<'a>(&'a [u8], usize);
    impl Read for Fragmented<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            self.1 += 1;
            match self.1 % 4 {
                1 => Err(Interrupted.into()),
                2 | 3 => Err(WouldBlock.into()),
                _ => self.0.read(&mut buf[..1]),
            }
        }
    }
    let data = [0, 3, 5, 0, 2, 7, 0, 1, 255, 255];
    let mut input = Fragmented(&data, 0);
    let mut out = Output::default();
    let mut state = Relay::default();
    for received in 0..=data.len() {
        for _ in 0..2 {
            assert_eq!(
                pump(&mut state, &mut input, &mut out).unwrap(),
                Status::NeedInput
            );
            assert_eq!(input.0, &data[received..]);
            let (frames, sent) = match received {
                0..6 => (0, 0),
                6..10 => (1, 3),
                _ => (2, 4),
            };
            assert_eq!(out.boundaries, [3, 4][..frames]);
            assert_eq!(out.bytes, [5, 0, 2, 255][..sent]);
        }
    }
    assert_eq!(
        pump(&mut state, &mut input, &mut out).unwrap(),
        Status::Complete(2)
    );
    terminal(&mut state, Status::Complete(2));
}

#[test]
fn partial_writes_and_flush_barriers() {
    let mut input = &[0, 3, 2, 1, 9, 10, 0, 1, 7, 7][..];
    let mut state = Relay::default();
    let mut out = Output {
        writes: [
            Ok(1),
            Err(Interrupted.into()),
            Err(WouldBlock.into()),
            Err(WouldBlock.into()),
            Ok(1),
            Err(Interrupted.into()),
        ]
        .into(),
        flushes: [
            Err(WouldBlock.into()),
            Err(Interrupted.into()),
            Err(WouldBlock.into()),
        ]
        .into(),
        ..Output::default()
    };
    for n in [1, 1, 3, 3] {
        assert_eq!(
            pump(&mut state, &mut input, &mut out).unwrap(),
            Status::NeedOutput
        );
        assert_eq!(out.bytes, [2, 1, 9][..n]);
        assert!(out.boundaries.is_empty());
        assert_eq!(input, [0, 1, 7, 7]);
    }
    assert_eq!(
        pump(&mut state, &mut input, &mut out).unwrap(),
        Status::Complete(2)
    );
    assert_eq!(out.bytes, [2, 1, 9, 7]);
    assert_eq!(out.boundaries, [3, 4]);
}

#[test]
fn heartbeat_and_maximum_payload() {
    let mut stream = vec![0, 0, 0, 255, 255];
    stream.extend([128; 65535]);
    stream.extend([128, 0, 0, 0]);
    let mut input = stream.as_slice();
    let mut out = Output {
        flushes: [Err(WouldBlock.into())].into(),
        ..Output::default()
    };
    let mut state = Relay::default();
    assert_eq!(
        pump(&mut state, &mut input, &mut out).unwrap(),
        Status::NeedOutput
    );
    assert_eq!(input, &stream[3..]);
    assert!(out.bytes.is_empty());
    assert_eq!(
        pump(&mut state, &mut input, &mut out).unwrap(),
        Status::Complete(3)
    );
    assert_eq!(out.bytes, &stream[5..65540]);
    assert_eq!(out.boundaries, [0, 65535, 65535]);

    let mut empty = Relay::default();
    assert_eq!(
        pump(&mut empty, &mut io::empty(), &mut Closed).unwrap(),
        Status::Complete(0)
    );
    terminal(&mut empty, Status::Complete(0));
}

#[test]
fn damage_stops_at_the_bad_frame() {
    let stream = [0, 1, 6, 6, 0, 2, 7, 8, 0, 0, 0, 0];
    for end in [5, 6, 7, 8, 12] {
        let mut input = &stream[..end];
        let mut state = Relay::default();
        let mut out = Output::default();
        let error = pump(&mut state, &mut input, &mut out).unwrap_err();
        assert_eq!(
            error.kind(),
            if end < 9 { UnexpectedEof } else { InvalidData }
        );
        assert_eq!(input, &stream[end.min(9)..end]);
        assert_eq!(out.bytes, [6]);
        assert_eq!(out.boundaries, [1]);
        terminal(&mut state, Status::Failed);
    }
}

#[test]
fn transport_errors_and_zero_write() {
    struct Fault;
    impl Read for Fault {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::new(ConnectionReset, "upstream"))
        }
    }
    let data = [0, 2, 1, 5, 4, 0, 0, 0];
    for end in 0..=4 {
        let mut state = Relay::default();
        let e = pump(&mut state, &mut data[..end].chain(Fault), &mut Closed).unwrap_err();
        assert_eq!(e.kind(), ConnectionReset);
        assert_eq!(e.to_string(), "upstream");
        terminal(&mut state, Status::Failed);
    }
    for (at, kind) in [(1, WriteZero), (1, BrokenPipe), (2, BrokenPipe)] {
        let mut state = Relay::default();
        let mut out = Output::default();
        let failure = io::Error::new(BrokenPipe, "downstream");
        if at == 2 {
            out.flushes.push_back(Err(failure));
        } else {
            out.writes.push_back(Ok(1));
            out.writes.push_back(if kind == WriteZero {
                Ok(0)
            } else {
                Err(failure)
            });
        }
        let mut input = data.as_slice();
        let e = pump(&mut state, &mut input, &mut out).unwrap_err();
        assert_eq!(e.kind(), kind);
        if kind == BrokenPipe {
            assert_eq!(e.to_string(), "downstream");
        }
        assert_eq!(out.bytes, [1, 5][..at]);
        assert!(out.boundaries.is_empty());
        assert_eq!(input, &data[5..]);
        terminal(&mut state, Status::Failed);
    }
}
