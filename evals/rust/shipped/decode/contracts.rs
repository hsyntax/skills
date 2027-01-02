use decode::{Error, Stats, summarize};
use std::collections::BTreeMap;
use std::io::{self, ErrorKind, Read, Write};
use std::process::{Command, Stdio};

type Record = (u64, u32, i32);

fn dump(records: &[Record]) -> Vec<u8> {
    let mut bytes = b"SNS1".to_vec();
    for &(at, sensor, value) in records {
        bytes.extend(at.to_le_bytes());
        bytes.extend(sensor.to_le_bytes());
        bytes.extend(value.to_le_bytes());
    }
    bytes
}

fn model(records: &[Record]) -> Vec<Stats> {
    let mut rows = BTreeMap::<u32, Stats>::new();
    for &(at, sensor, value) in records {
        if at == 0 {
            continue;
        }
        let row = rows.entry(sensor).or_insert(Stats {
            sensor,
            count: 0,
            min: i32::MAX,
            max: i32::MIN,
            sum: 0,
        });
        row.count += 1;
        row.min = row.min.min(value);
        row.max = row.max.max(value);
        row.sum += i64::from(value);
    }
    rows.into_values().collect()
}

fn generated(len: u64) -> Vec<Record> {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    (1..=len)
        .map(|at| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let at = if state % 11 == 0 { 0 } else { at };
            (
                at,
                (state >> 8) as u32 % 13 * 1_000_003,
                (state >> 24) as i32,
            )
        })
        .collect()
}

/// Returns between one and `step` bytes per call and interrupts every third call.
struct Choppy<'a> {
    data: &'a [u8],
    step: usize,
    calls: usize,
    fail_after: Option<usize>,
    sent: usize,
}

impl Read for Choppy<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.calls += 1;
        if self.calls % 3 == 0 {
            return Err(ErrorKind::Interrupted.into());
        }
        if self.fail_after.is_some_and(|limit| self.sent >= limit) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let mut n = (1 + self.calls % self.step)
            .min(self.data.len())
            .min(buffer.len());
        if let Some(limit) = self.fail_after {
            n = n.min(limit - self.sent);
        }
        buffer[..n].copy_from_slice(&self.data[..n]);
        self.data = &self.data[n..];
        self.sent += n;
        Ok(n)
    }
}

fn choppy(data: &[u8], step: usize, fail_after: Option<usize>) -> Choppy<'_> {
    Choppy {
        data,
        step,
        calls: 0,
        fail_after,
        sent: 0,
    }
}

#[test]
fn short_and_interrupted_reads() {
    let records = generated(9_000);
    let bytes = dump(&records);
    let expected = model(&records);
    assert_eq!(summarize(&bytes[..]).unwrap(), expected);
    for step in [1, 3, 16, 17, 4096, 70_000] {
        assert_eq!(
            summarize(choppy(&bytes, step, None)).unwrap(),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn magic_and_truncation() {
    for bad in [&b""[..], b"S", b"SNS", b"SNS2", b"1SNS", b"\0\0\0\0SNS1"] {
        assert!(matches!(summarize(bad), Err(Error::BadMagic)), "{bad:?}");
    }
    assert_eq!(summarize(&b"SNS1"[..]).unwrap(), []);
    let records = generated(5_000);
    let bytes = dump(&records);
    for (whole, extra) in [(0, 1), (0, 15), (1, 8), (4_095, 3), (4_096, 1), (4_999, 15)] {
        let cut = &bytes[..4 + whole * 16 + extra];
        for step in [1, 64, 70_000] {
            match summarize(choppy(cut, step, None)) {
                Err(Error::Truncated { records }) => assert_eq!(records, whole as u64),
                other => panic!("{whole} records and {extra} bytes gave {other:?}"),
            }
        }
    }
}

#[test]
fn extremes_and_padding() {
    let records = [
        (1, 5, 40),
        (2, 5, 7),
        (0, 5, -1_000),
        (3, u32::MAX, i32::MIN),
        (4, 0, i32::MAX),
        (5, 0, i32::MAX),
        (6, u32::MAX, i32::MIN),
        (0, 77, 1),
        (7, 0, i32::MAX),
    ];
    let stats = summarize(&dump(&records)[..]).unwrap();
    assert_eq!(stats, model(&records));
    assert_eq!(stats.len(), 3);
    assert_eq!(
        (stats[0].sensor, stats[0].sum),
        (0, 3 * i64::from(i32::MAX))
    );
    assert_eq!((stats[1].min, stats[1].max, stats[1].count), (7, 40, 2));
    assert_eq!(stats[2].sum, 2 * i64::from(i32::MIN));
}

#[test]
fn read_errors_keep_their_kind() {
    let bytes = dump(&generated(300));
    for limit in [0, 2, 4, 20, 4_000] {
        match summarize(choppy(&bytes, 50, Some(limit))) {
            Err(Error::Io(error)) => assert_eq!(error.kind(), ErrorKind::PermissionDenied),
            other => panic!("failure after {limit} bytes gave {other:?}"),
        }
    }
}

#[test]
fn binary_prints_rows_or_nothing() {
    let run = |input: &[u8]| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_decode"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).unwrap();
        child.wait_with_output().unwrap()
    };
    let mut bytes = dump(&[(1, 300, 9), (2, 2, -4), (3, 300, 5), (0, 8, 8)]);
    let good = run(&bytes);
    assert!(good.status.success());
    assert_eq!(good.stdout, b"2 1 -4 -4 -4\n300 2 5 9 14\n");
    bytes.push(0);
    for bad in [&bytes[..], b"nope"] {
        let failed = run(bad);
        assert_eq!(failed.status.code(), Some(1));
        assert!(failed.stdout.is_empty());
        assert!(!failed.stderr.is_empty());
    }
}
