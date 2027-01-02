use rustc_hash::FxHashMap;
use std::io::{self, ErrorKind, Read};
use zerocopy::byteorder::little_endian::{I32, U32, U64};
use zerocopy::{FromBytes, Immutable, KnownLayout};

pub const MAGIC: [u8; 4] = *b"SNS1";
pub const RECORD: usize = 16;

/// Records decoded per read. 64 KiB matches a full Linux pipe.
const BATCH: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stats {
    pub sensor: u32,
    pub count: u64,
    pub min: i32,
    pub max: i32,
    pub sum: i64,
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    BadMagic,
    /// The stream ended inside a record after this many complete records.
    Truncated {
        records: u64,
    },
}

/// The wire layout. Byte-order types keep it correct on any host and unaligned.
#[derive(FromBytes, Immutable, KnownLayout)]
#[repr(C)]
struct Record {
    at: U64,
    sensor: U32,
    value: I32,
}

const _: () = assert!(size_of::<Record>() == RECORD);

/// Summarizes a dump in memory proportional to the number of distinct sensors.
///
/// # Errors
///
/// `BadMagic` for a missing header, `Truncated` for a partial final record and
/// `Io` for any read error other than an interruption.
pub fn summarize(mut input: impl Read) -> Result<Vec<Stats>, Error> {
    let mut magic = [0; 4];
    if fill(&mut input, &mut magic)? != magic.len() || magic != MAGIC {
        return Err(Error::BadMagic);
    }
    let mut sensors = FxHashMap::<u32, Stats>::default();
    let mut buffer = vec![0; BATCH * RECORD];
    let mut records = 0u64;
    loop {
        let len = fill(&mut input, &mut buffer)?;
        let (whole, partial) = buffer[..len].split_at(len - len % RECORD);
        let batch = <[Record]>::ref_from_bytes(whole).expect("whole records, alignment 1");
        for record in batch {
            if record.at.get() != 0 {
                add(&mut sensors, record.sensor.get(), record.value.get());
            }
        }
        records += batch.len() as u64;
        if !partial.is_empty() {
            return Err(Error::Truncated { records });
        }
        if len < buffer.len() {
            break;
        }
    }
    let mut stats: Vec<Stats> = sensors.into_values().collect();
    stats.sort_unstable_by_key(|row| row.sensor);
    Ok(stats)
}

fn add(sensors: &mut FxHashMap<u32, Stats>, sensor: u32, value: i32) {
    let row = sensors.entry(sensor).or_insert(Stats {
        sensor,
        count: 0,
        min: value,
        max: value,
        sum: 0,
    });
    row.count += 1;
    row.min = row.min.min(value);
    row.max = row.max.max(value);
    // Fewer than 2^32 records of at most 2^31 in magnitude cannot overflow.
    row.sum += i64::from(value);
}

/// Reads until the buffer is full or the stream ends. Returns the bytes read.
fn fill(input: &mut impl Read, buffer: &mut [u8]) -> Result<usize, Error> {
    let mut len = 0;
    while len < buffer.len() {
        match input.read(&mut buffer[len..]) {
            Ok(0) => break,
            Ok(n) => len += n,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(Error::Io(e)),
        }
    }
    Ok(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dump(records: &[(u64, u32, i32)]) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        for &(at, sensor, value) in records {
            bytes.extend(at.to_le_bytes());
            bytes.extend(sensor.to_le_bytes());
            bytes.extend(value.to_le_bytes());
        }
        bytes
    }

    fn row(sensor: u32, count: u64, min: i32, max: i32, sum: i64) -> Stats {
        Stats {
            sensor,
            count,
            min,
            max,
            sum,
        }
    }

    /// Hands out one byte at a time and interrupts every other call.
    struct Trickle<'a>(&'a [u8], bool);

    impl Read for Trickle<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.1 = !self.1;
            if self.1 {
                return Err(ErrorKind::Interrupted.into());
            }
            let n = self.0.len().min(buffer.len()).min(1);
            buffer[..n].copy_from_slice(&self.0[..n]);
            self.0 = &self.0[n..];
            Ok(n)
        }
    }

    #[test]
    fn legacy() {
        let stats = summarize(&dump(&[(9, 7, -5)])[..]).unwrap();
        assert_eq!(stats, [row(7, 1, -5, -5, -5)]);
    }

    #[test]
    fn sorts_sensors_and_keeps_signed_extremes() {
        let records = [
            (1, 9, 4),
            (2, 3, i32::MAX),
            (3, 9, 6),
            (4, 3, i32::MAX),
            (5, u32::MAX, i32::MIN),
        ];
        assert_eq!(
            summarize(&dump(&records)[..]).unwrap(),
            [
                row(3, 2, i32::MAX, i32::MAX, 2 * i64::from(i32::MAX)),
                row(9, 2, 4, 6, 10),
                row(u32::MAX, 1, i32::MIN, i32::MIN, i64::from(i32::MIN)),
            ]
        );
    }

    #[test]
    fn padding_is_skipped_but_counted() {
        let mut bytes = dump(&[(0, 1, 50), (7, 2, 5), (0, 2, -9)]);
        assert_eq!(summarize(&bytes[..]).unwrap(), [row(2, 1, 5, 5, 5)]);
        bytes.extend([1, 2, 3]);
        assert!(matches!(
            summarize(&bytes[..]),
            Err(Error::Truncated { records: 3 })
        ));
    }

    #[test]
    fn header_and_partial_records_are_rejected() {
        for bad in [&b""[..], b"SNS", b"SNS2", b"sns1\0\0\0\0"] {
            assert!(matches!(summarize(bad), Err(Error::BadMagic)), "{bad:?}");
        }
        assert!(summarize(&MAGIC[..]).unwrap().is_empty());
        let bytes = dump(&[(1, 1, 1), (2, 1, 2)]);
        for cut in 1..RECORD {
            let partial = &bytes[..bytes.len() - cut];
            assert!(matches!(
                summarize(partial),
                Err(Error::Truncated { records: 1 })
            ));
        }
    }

    #[test]
    fn short_and_interrupted_reads_cross_the_batch_boundary() {
        let extra = u32::try_from(BATCH).unwrap() + 3;
        let records: Vec<_> = (1..=extra)
            .map(|n| (u64::from(n), n % 5, n.cast_signed() - 100))
            .collect();
        let bytes = dump(&records);
        let expected = summarize(&bytes[..]).unwrap();
        assert_eq!(expected.iter().map(|row| row.count).sum::<u64>(), 4099);
        assert_eq!(summarize(Trickle(&bytes, false)).unwrap(), expected);
    }

    #[test]
    fn read_errors_keep_their_kind() {
        struct Denied;
        impl Read for Denied {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(ErrorKind::PermissionDenied.into())
            }
        }
        let header = &MAGIC[..];
        for result in [summarize(Denied), summarize(header.chain(Denied))] {
            assert!(matches!(result, Err(Error::Io(e)) if e.kind() == ErrorKind::PermissionDenied));
        }
    }
}
