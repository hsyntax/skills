# Replay message loss, duplication and reordering

Queue each ID once, in order of first delivery. Send 10 then 20. Duplicate 10 and drop its first reply **after** acceptance. A second reply before timeout prevents a retry.

```sh
cargo new --lib delivery
cd delivery
cargo add --dev rand_chacha@0.9
```

Replace `src/lib.rs`. Call the same `Inbox::submit` as the transport. Check the result against a list of first arrivals after each event.

The plan gives arrival ticks for 10, 20 and the copy of 10. Jump to the next tick. Break ties by insertion order. The timeout queued first at tick 6 beats a reply scheduled later for that tick.

```rust
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Inbox {
    seen: BTreeSet<u64>,
    jobs: Vec<u64>,
}

impl Inbox {
    pub fn jobs(&self) -> &[u64] {
        &self.jobs
    }

    pub fn submit(&mut self, id: u64) {
        if self.seen.insert(id) {
            self.jobs.push(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_chacha::ChaCha8Rng;
    use rand_chacha::rand_core::{RngCore, SeedableRng};
    use std::collections::BTreeMap;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Event {
        Deliver(u64),
        Retry(u64),
        Lost(u64),
        Ack(u64),
        Timeout(u64),
    }
    use Event::*;

    fn run([a, b, copy]: [u32; 3]) -> Vec<(u32, Event)> {
        let mut queue = BTreeMap::<u32, Vec<Event>>::new();
        for (at, event) in [
            (a, Deliver(10)),
            (b, Deliver(20)),
            (copy, Deliver(10)),
            (6, Timeout(10)),
            (6, Timeout(20)),
        ] {
            queue.entry(at).or_default().push(event);
        }

        let mut trace = Vec::new();
        let mut inbox = Inbox::default();
        let mut expected = Vec::new();
        let mut waiting = BTreeSet::from([10, 20]);
        let mut dropped = false;

        while let Some((now, batch)) = queue.pop_first() {
            for event in batch {
                assert!(now <= 12 && trace.len() < 12, "budget exhausted: {trace:?}");
                trace.push((now, event));
                let mut next = |e| queue.entry(now + 1).or_default().push(e);
                match event {
                    Deliver(id) | Retry(id) => {
                        inbox.submit(id);
                        if !expected.contains(&id) {
                            expected.push(id);
                        }
                        if id == 10 && !dropped {
                            dropped = true;
                            next(Lost(id));
                        } else {
                            next(Ack(id));
                        }
                    }
                    Lost(_) => {}
                    Ack(id) => {
                        waiting.remove(&id);
                    }
                    Timeout(id) if waiting.contains(&id) => next(Retry(id)),
                    Timeout(_) => {}
                }
                assert_eq!(inbox.jobs(), expected, "trace={trace:?}");
            }
        }
        assert!(
            waiting.is_empty() && inbox.jobs().len() == 2,
            "trace={trace:?}"
        );
        trace
    }

    #[test]
    fn lost_reply_and_late_duplicate() {
        assert_eq!(
            run([3, 1, 9]),
            [
                (1, Deliver(20)),
                (2, Ack(20)),
                (3, Deliver(10)),
                (4, Lost(10)),
                (6, Timeout(10)),
                (6, Timeout(20)),
                (7, Retry(10)),
                (8, Ack(10)),
                (9, Deliver(10)),
                (10, Ack(10)),
            ]
        );
    }

    #[test]
    fn replay_seeded_schedules() {
        let mut retried = BTreeSet::new();
        for seed in 0..32 {
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            let plan = [
                1 + rng.next_u32() % 4,
                1 + rng.next_u32() % 4,
                2 + rng.next_u32() % 9,
            ];
            eprintln!("seed={seed} plan={plan:?}");
            let trace = run(plan);
            assert_eq!(trace, run(plan));
            assert!(trace.iter().any(|&(_, e)| e == Lost(10)));
            retried.insert(trace.iter().any(|&(_, e)| e == Retry(10)));
        }
        assert_eq!(retried, BTreeSet::from([false, true]));
    }
}
```

Run `cargo test`. Expect 20 first, then a lost reply for 10, a retry and a late copy. Drain the queue after both replies to catch late duplicates.

Replay each of 32 seeds from fresh state. Require both retry and no-retry cases. Save a failing seed, plan and trace. Reduce the plan to literals like `run([3, 1, 9])` and assert the events so generator changes preserve replay. Run `cargo test tests::lost_reply_and_late_duplicate -- --exact`.

In a scratch copy, push every job in `submit`. At tick 7, expect the fixed test to fail with `[20, 10, 10]` (expected `[20, 10]`). Restore the guard and rerun both tests.

**Bounds** — One inbox lifetime, one timeout per ID, one lost reply. Five initial events, at most one successor each. Fail past 12 events or tick 12. Progress assumes later replies arrive. Test restarts and real transport separately.
