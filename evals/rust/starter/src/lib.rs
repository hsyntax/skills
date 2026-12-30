#[cfg(feature = "model")]
use loom::sync::atomic::{AtomicBool, Ordering};
#[cfg(not(feature = "model"))]
use std::sync::atomic::{AtomicBool, Ordering};

pub fn parse_record(_record: &str) -> Option<(&str, u32)> {
    todo!()
}

pub fn best_three(values: &[u32]) -> Vec<usize> {
    let mut indices: Vec<_> = (0..values.len()).collect();
    indices.sort_by_key(|&i| std::cmp::Reverse(values[i]));
    indices.truncate(3);
    indices
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Busy,
    Invalid,
}

pub fn fetch(_request: impl FnMut() -> Result<u32, Failure>) -> Result<u32, Failure> {
    todo!()
}

pub fn claim(taken: &AtomicBool) -> bool {
    if taken.load(Ordering::SeqCst) {
        return false;
    }
    taken.store(true, Ordering::SeqCst);
    true
}

#[derive(Default)]
pub struct Readings(Vec<u32>);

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
    sensor(path.strip_prefix("sensors/")?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn legacy_path() {
        assert_eq!(super::sensor_path("sensors/inside"), Some(2));
    }
}
