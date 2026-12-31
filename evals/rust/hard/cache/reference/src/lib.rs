#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub at: u64,
    pub key: u32,
    pub op: Op,
}

#[derive(Clone, Copy, Debug)]
pub enum Op {
    Read,
    Put {
        value: u32,
        cost: u32,
        expires_at: u64,
    },
}

use std::collections::{BTreeSet, HashMap};

struct Entry {
    value: u32,
    cost: u32,
    deadline: u64,
    touched: usize,
}

#[derive(Default)]
struct Cache {
    used: u32,
    entries: HashMap<u32, Entry>,
    expiry: BTreeSet<(u64, u32)>,
    recency: BTreeSet<(usize, u32)>,
}

impl Cache {
    // Both indexes contain exactly one record per resident key.
    fn remove(&mut self, key: u32) {
        if let Some(old) = self.entries.remove(&key) {
            self.used -= old.cost;
            self.expiry.remove(&(old.deadline, key));
            self.recency.remove(&(old.touched, key));
        }
    }

    fn read(&mut self, key: u32, step: usize) -> Option<u32> {
        let entry = self.entries.get_mut(&key)?;
        self.recency.remove(&(entry.touched, key));
        entry.touched = step;
        self.recency.insert((step, key));
        Some(entry.value)
    }
}

pub fn replay(budget: u32, events: &[Event]) -> Vec<Option<u32>> {
    let mut cache = Cache::default();
    let reads = events.iter().filter(|e| matches!(e.op, Op::Read)).count();
    let mut answers = Vec::with_capacity(reads);
    for (step, &Event { at, key, op }) in events.iter().enumerate() {
        while let Some(&(deadline, k)) = cache.expiry.first() {
            if deadline > at {
                break;
            }
            cache.remove(k);
        }
        match op {
            Op::Read => answers.push(cache.read(key, step)),
            Op::Put {
                value,
                cost,
                expires_at,
            } => {
                let cost = cost.max(1);
                if cost > budget {
                    continue;
                }
                cache.remove(key);
                if expires_at <= at {
                    continue;
                }
                while cache.used > budget - cost {
                    let &(_, victim) = cache.recency.first().unwrap();
                    cache.remove(victim);
                }
                cache.used += cost;
                cache.expiry.insert((expires_at, key));
                cache.recency.insert((step, key));
                cache.entries.insert(
                    key,
                    Entry {
                        value,
                        cost,
                        deadline: expires_at,
                        touched: step,
                    },
                );
            }
        }
    }
    answers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        let trace = [
            Event {
                at: 1,
                key: 7,
                op: Op::Put {
                    value: 42,
                    cost: 2,
                    expires_at: 9,
                },
            },
            Event {
                at: 3,
                key: 7,
                op: Op::Read,
            },
        ];
        assert_eq!(replay(2, &trace), [Some(42)]);
    }

    fn put(at: u64, key: u32, value: u32, cost: u32, expires_at: u64) -> Event {
        Event {
            at,
            key,
            op: Op::Put {
                value,
                cost,
                expires_at,
            },
        }
    }

    fn read(at: u64, key: u32) -> Event {
        Event {
            at,
            key,
            op: Op::Read,
        }
    }

    #[test]
    fn expiry_frees_space_before_eviction() {
        let trace = [
            put(1, 1, 10, 2, 8),
            put(2, 2, 20, 2, 4),
            read(3, 2),
            put(4, 3, 30, 2, 8),
            read(5, 1),
            read(5, 2),
            read(8, 3),
        ];
        assert_eq!(replay(4, &trace), [Some(20), Some(10), None, None]);
    }

    #[test]
    fn replacement_cancels_old_deadline_and_reclaims_cost() {
        let trace = [
            put(0, 1, 11, 1, 10),
            put(1, 2, 22, 3, 3),
            put(2, 2, 23, 1, 10),
            put(3, 3, 33, 2, 5),
            read(4, 1),
            read(4, 2),
            put(5, 2, 24, 1, 5),
            read(6, 2),
        ];
        assert_eq!(replay(4, &trace), [Some(11), Some(23), None]);
    }

    #[test]
    fn rejected_writes_preserve_value_and_age() {
        let trace = [
            put(0, 1, 10, 1, 9),
            put(1, 2, 20, 1, 9),
            put(2, 2, 21, 3, 8),
            read(3, 2),
            put(4, 1, 11, 3, 4),
            put(5, 3, 30, 1, 9),
            read(6, 1),
            read(6, 2),
        ];
        assert_eq!(replay(2, &trace), [Some(20), None, Some(20)]);
    }

    #[test]
    fn hits_break_ties_by_input_order_before_multiple_evictions() {
        let trace = [
            put(0, 1, 10, 0, 1),
            put(0, 2, 20, 1, 1),
            put(0, 3, 30, 1, 1),
            read(0, 1),
            put(0, 4, 40, 2, 1),
            read(0, 1),
            read(0, 2),
            read(0, 3),
            read(0, 4),
        ];
        assert_eq!(
            replay(3, &trace),
            [Some(10), Some(10), None, None, Some(40)]
        );
        assert_eq!(replay(0, &trace), [None; 5]);
    }
}
