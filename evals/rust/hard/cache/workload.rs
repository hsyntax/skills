use cache::{Event, Op};
use std::hint::black_box;

fn put(at: u64, key: u32, cost: u32, expires_at: u64) -> Event {
    Event {
        at,
        key,
        op: Op::Put {
            value: key ^ at as u32,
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

pub fn workload(case: &str) -> (u64, impl FnMut() -> u64) {
    let mut events = Vec::new();
    let mut expected = Vec::new();
    let budget = match case {
        "churn" => {
            for round in 0..128 {
                let t = 4 * round;
                for i in 0..512 {
                    events.push(put(t, i, 2, u64::MAX));
                }
                for i in 0..512 {
                    events.push(put(t + 1, i, 2, if i < 256 { t + 2 } else { t + 4 }));
                }
                // Expiry frees 512 units. Eviction must free another 256.
                for i in 512..704 {
                    events.push(put(t + 2, i, 4, t + 4));
                }
                for i in [0, 255, 256, 383, 384, 511, 512, 703] {
                    events.push(read(t + 3, i));
                    expected.push(match i {
                        0..384 => None,
                        384..512 => Some(i ^ (t + 1) as u32),
                        _ => Some(i ^ (t + 2) as u32),
                    });
                }
            }
            1024
        }
        "hits" => {
            let size = 8192;
            events.extend((0..size).map(|i| put(0, i, 1, u64::MAX)));
            let key = |pass: u32, i: u32| (i * 4051 + pass * 97) % size;
            for pass in 1..=16 {
                for i in 0..size {
                    let k = key(pass, i);
                    events.push(read(u64::from(pass), k));
                    expected.push(Some(k));
                }
            }
            // The odd stride permutes all keys. Evict the first 512 from the last pass.
            events.extend((size..size + 512).map(|i| put(17, i, 1, u64::MAX)));
            for i in 0..1024 {
                let k = key(16, i);
                events.push(read(18, k));
                expected.push((i >= 512).then_some(k));
            }
            size
        }
        _ => panic!(),
    };
    (expected.len() as u64, move || {
        let answers = cache::replay(budget, black_box(&events));
        assert_eq!(answers.len(), expected.len());
        assert!(answers == expected);
        answers.len() as u64
    })
}
