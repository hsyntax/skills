use cache::{Event, Op, replay};

fn read(at: u64, key: u32) -> Event {
    Event {
        at,
        key,
        op: Op::Read,
    }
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

// Oldest first. Recompute cost from scratch and filter the entire list at each tick.
fn model(budget: u32, trace: &[Event]) -> Vec<Option<u32>> {
    let mut live: Vec<(u32, u32, u32, u64)> = Vec::new();
    let mut answers = Vec::new();
    for &Event { at, key, op } in trace {
        live.retain(|e| e.3 > at);
        match op {
            Op::Read => answers.push(live.iter().position(|e| e.0 == key).map(|i| {
                let hit = live.remove(i);
                live.push(hit);
                hit.1
            })),
            Op::Put {
                value,
                cost,
                expires_at,
            } if cost.max(1) <= budget => {
                live.retain(|e| e.0 != key);
                if expires_at > at {
                    live.push((key, value, cost.max(1), expires_at));
                    while live.iter().map(|e| u64::from(e.2)).sum::<u64>() > u64::from(budget) {
                        live.remove(0);
                    }
                }
            }
            _ => {}
        }
    }
    answers
}

#[test]
fn simultaneous_expiry_and_reuse() {
    let trace = [
        put(1, 9, 10, 1, 4),
        put(2, 9, 11, 1, 7),
        put(2, 7, 70, 1, 4),
        put(2, 6, 60, 1, 4),
        read(3, 6),
        put(4, 4, 40, 2, 6),
        read(4, 4),
        read(4, 9),
        read(4, 7),
        read(6, 4),
        read(7, 9),
    ];
    assert_eq!(
        replay(3, &trace),
        [Some(60), Some(40), Some(11), None, None, None]
    );
}

#[test]
fn admission_and_recency() {
    let trace = [
        put(1, 1, 10, 2, 8),
        put(1, 2, 20, 0, 8),
        put(1, 3, 30, 1, 8),
        put(1, 1, 11, 5, 8),
        read(1, 1),
        put(1, 2, 21, 5, 1),
        put(1, 4, 40, 1, 8),
        put(1, 3, 31, 5, 0),
        read(1, 2),
        read(1, 3),
        put(1, 1, 12, 4, 0),
        read(1, 1),
        read(1, 4),
    ];
    assert_eq!(
        replay(4, &trace),
        [Some(10), None, Some(30), None, Some(40)]
    );
    assert_eq!(replay(0, &trace), [None; 5]);
}

#[test]
fn full_width_inputs() {
    let last = u64::MAX;
    let max = u32::MAX;
    assert!(replay(max, &[]).is_empty());
    let trace = [
        put(0, 0, max, max - 1, last),
        put(0, max, 0, 0, last),
        read(last - 2, 0),
        put(last - 2, 1, 1, max, last),
        read(last - 1, max),
        read(last - 1, 0),
        read(last - 1, 1),
        read(last, 1),
    ];
    assert_eq!(replay(max, &trace), [Some(max), None, None, Some(1), None]);
}

#[test]
fn mixed_traces() {
    for seed in 1..=48u64 {
        let mut state = seed;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            (state >> 32) as u32
        };
        let mut at = 10;
        let mut trace = Vec::new();
        for _ in 0..512 {
            at += u64::from(next().is_multiple_of(3));
            let key = next() % 12;
            trace.push(if next() % 5 < 2 {
                read(at, key)
            } else {
                put(
                    at,
                    key,
                    next(),
                    next() % 10,
                    at + u64::from(next() % 12) - 1,
                )
            });
        }
        trace.extend((0..12).map(|key| read(at, key)));
        for budget in [0, 1, 7, 24, 128] {
            assert_eq!(
                replay(budget, &trace),
                model(budget, &trace),
                "seed {seed}, budget {budget}"
            );
        }
    }
}
