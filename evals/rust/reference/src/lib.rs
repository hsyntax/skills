#[cfg(feature = "model")]
use loom::sync::atomic::{AtomicBool, Ordering};
use smallvec::SmallVec;
#[cfg(not(feature = "model"))]
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub fn parse_record(record: &str) -> Option<(&str, u32)> {
    let (key, number) = record.split_once('=')?;
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    // The unsigned integer parser alone would accept a leading plus sign.
    if !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((key, number.parse().ok()?))
}

pub fn best_three(values: &[u32]) -> Vec<usize> {
    let mut winners = Vec::with_capacity(values.len().min(3));
    for (i, &score) in values.iter().enumerate() {
        // Keep earlier ties and make room before inserting a new winner.
        let rank = winners.partition_point(|&j| values[j] >= score);
        if rank < 3 {
            if winners.len() == 3 {
                winners.pop();
            }
            winners.insert(rank, i);
        }
    }
    winners
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Busy,
    Invalid,
}

pub fn fetch(request: impl FnMut() -> Result<u32, Failure>) -> Result<u32, Failure> {
    attempt(request, std::thread::sleep)
}

fn attempt(
    mut request: impl FnMut() -> Result<u32, Failure>,
    mut wait: impl FnMut(Duration),
) -> Result<u32, Failure> {
    for ms in [10, 20] {
        match request() {
            Err(Failure::Busy) => wait(Duration::from_millis(ms)),
            other => return other,
        }
    }
    request()
}

pub fn claim(taken: &AtomicBool) -> bool {
    !taken.swap(true, Ordering::SeqCst)
}

#[derive(Default)]
pub struct Readings(SmallVec<[u32; 4]>);

impl Readings {
    pub fn push(&mut self, value: u32) {
        self.0.push(value);
    }

    pub fn values(&self) -> &[u32] {
        &self.0
    }
}

fn sensor(key: &str) -> Option<u16> {
    match key {
        "outdoor" => Some(1),
        "inside" | "indoor" => Some(2),
        _ => None,
    }
}

pub fn sensor_path(path: &str) -> Option<u16> {
    let (prefix, key) = path.split_once('/')?;
    match prefix {
        "sensors" | "devices" => sensor(key),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn legacy_path() {
        assert_eq!(super::sensor_path("sensors/inside"), Some(2));
    }

    #[test]
    fn backoff() {
        use super::Failure::*;
        let mut waits = Vec::new();
        let mut requests = [Err(Busy), Err(Busy), Err(Invalid)].into_iter();
        let response = super::attempt(|| requests.next().unwrap(), |d| waits.push(d.as_millis()));
        assert_eq!(response, Err(Invalid));
        assert_eq!(waits, [10, 20]);
    }
}
