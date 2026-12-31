use relay::{Relay, Status, pump};
use std::io::{self, Write};

struct Sink<'a> {
    expected: &'a [u8],
    ends: &'a [usize],
    sent: usize,
    credit: usize,
}

impl Write for Sink<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.credit == 0 {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let n = bytes.len().min(self.credit);
        assert_eq!(&bytes[..n], &self.expected[self.sent..self.sent + n]);
        self.sent += n;
        self.credit -= n;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        assert_eq!(self.sent, self.ends[0]);
        self.ends = &self.ends[1..];
        Ok(())
    }
}

pub fn workload(case: &str) -> (u64, impl FnMut() -> u64) {
    let (frames, size, quota): (usize, u16, usize) = match case {
        "heartbeats" => (32768, 13, usize::MAX),
        "slow_sink" => (32, u16::MAX, 127),
        _ => panic!("unknown case"),
    };
    let mut input = Vec::new();
    let mut expected = Vec::new();
    let mut ends = Vec::new();
    for i in 0..frames {
        let len = if case == "heartbeats" && i % 2 == 0 {
            0
        } else {
            size
        };
        input.extend(len.to_be_bytes());
        let mut check = 0;
        for j in 0..len {
            let byte = (i + usize::from(j)) as u8;
            input.push(byte);
            expected.push(byte);
            check ^= byte;
        }
        input.push(check);
        ends.push(expected.len());
    }

    (frames as u64, move || {
        let mut stream = std::hint::black_box(input.as_slice());
        let mut state = Relay::default();
        let mut sink = Sink {
            expected: &expected,
            ends: &ends,
            sent: 0,
            credit: quota,
        };
        loop {
            match pump(&mut state, &mut stream, &mut sink).unwrap() {
                Status::NeedOutput if sink.credit == 0 => sink.credit = quota,
                Status::Complete(count) => {
                    assert!(stream.is_empty() && sink.ends.is_empty());
                    assert_eq!(sink.sent, expected.len());
                    return count;
                }
                other => panic!("unexpected {other:?}"),
            }
        }
    })
}
