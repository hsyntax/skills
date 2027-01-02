use std::collections::HashMap;
use std::io::{self, Read};

pub const MAGIC: [u8; 4] = *b"SNS1";
pub const RECORD: usize = 16;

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

pub fn summarize(mut input: impl Read) -> Result<Vec<Stats>, Error> {
    let mut data = Vec::new();
    input.read_to_end(&mut data).map_err(Error::Io)?;
    if data.len() < 4 || data[..4] != MAGIC {
        return Err(Error::BadMagic);
    }
    let mut values: HashMap<u32, Vec<i32>> = HashMap::new();
    for record in data[4..].chunks(RECORD) {
        if record.len() < RECORD {
            break;
        }
        let sensor = u32::from_le_bytes(record[8..12].try_into().unwrap());
        let value = i32::from_le_bytes(record[12..16].try_into().unwrap());
        values.entry(sensor).or_default().push(value);
    }
    let mut stats: Vec<Stats> = values
        .iter()
        .map(|(&sensor, values)| Stats {
            sensor,
            count: values.len() as u64,
            min: values.iter().fold(0, |low, &v| low.min(v)),
            max: values.iter().fold(i32::MIN, |high, &v| high.max(v)),
            sum: values.iter().map(|&v| i64::from(v)).sum(),
        })
        .collect();
    stats.sort_by_key(|row| row.sensor);
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        let mut dump = MAGIC.to_vec();
        dump.extend(9u64.to_le_bytes());
        dump.extend(7u32.to_le_bytes());
        dump.extend((-5i32).to_le_bytes());
        let stats = summarize(&dump[..]).unwrap();
        assert_eq!(
            stats,
            [Stats {
                sensor: 7,
                count: 1,
                min: -5,
                max: -5,
                sum: -5
            }]
        );
    }
}
