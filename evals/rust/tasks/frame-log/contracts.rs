use frame_log::summarize;
use std::io::{self, ErrorKind, Read};

struct Fragments<'a> {
    data: &'a [u8],
    calls: usize,
}

impl Read for Fragments<'_> {
    fn read(&mut self, dest: &mut [u8]) -> io::Result<usize> {
        self.calls += 1;
        if self.calls % 3 == 1 {
            return Err(ErrorKind::Interrupted.into());
        }
        let n = dest.len().min(1);
        self.data.read(&mut dest[..n])
    }
}

#[test]
fn fragmented_interrupts_and_channels() {
    let bytes = [0, 0, 0, 255, 2, 0, 99, 99, 0, 3, 0, 255, 0, 255];
    let input = Fragments {
        data: &bytes,
        calls: 0,
    };
    assert_eq!(summarize(input, 0).unwrap(), (2, 510));
    assert_eq!(summarize(&bytes[..], 255).unwrap(), (1, 198));
    assert_eq!(summarize(&bytes[..], 8).unwrap(), (0, 0));
    assert_eq!(summarize(io::empty(), 0).unwrap(), (0, 0));
}

#[test]
fn full_length_and_little_endian() {
    let mut data = vec![4, 0, 1];
    data.extend([5; 256]);
    data.extend([4, 255, 255]);
    data.extend([253; 65535]);
    data.extend([4, 1, 0, 0]);
    assert_eq!(summarize(&data[..], 4).unwrap(), (3, 256 * 5 + 65535 * 253));
}

#[test]
fn truncated_after_valid_prefix() {
    let bytes = [4, 1, 0, 7, 9, 3, 0, 1, 2, 3];
    for end in 5..bytes.len() {
        for channel in [4, 9] {
            assert_eq!(
                summarize(&bytes[..end], channel).unwrap_err().kind(),
                ErrorKind::UnexpectedEof,
                "end={end} channel={channel}"
            );
        }
    }
}

#[test]
fn preserve_transport_error() {
    struct Fault;
    impl Read for Fault {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::new(ErrorKind::ConnectionReset, "sensor offline"))
        }
    }
    let bytes = [4, 0, 0, 9, 2, 0, 1, 2];
    for end in 0..=bytes.len() {
        let err = summarize(bytes[..end].chain(Fault), 4).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::ConnectionReset);
        assert!(err.to_string().contains("sensor offline"));
    }
}
