# Replay message loss, duplication and reordering

An inbox should queue each request ID once, in order of first delivery. The sender submits 10 then 20. The network duplicates 10 and drops its first acknowledgement **after** the inbox accepts it. If another acknowledgement arrives before the timeout, the sender can skip the retry.

```sh
cargo new --lib delivery
cd delivery
cargo add --dev rand_chacha@0.9
```

Replace `src/lib.rs`. The test drives the same `Inbox::submit` that a transport adapter would call. A separate list of first arrivals checks the public result after every event. The three plan values give the arrival ticks of 10, 20 and the extra copy of 10. The clock jumps to the earliest queued tick. Ties follow insertion order, so a timeout already queued for tick 6 wins a tie with a later scheduled reply.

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

Run `cargo test`. The fixed trace shows request 20 arriving first, a lost reply, a retry and an extra copy arriving after success. Drain the queue even when the sender has received both replies. Otherwise a late duplicate can escape the assertions.

The sweep checks 32 seeds, repeats each plan from fresh state and requires runs both with and without a retry. For a failure, keep the printed seed, plan and trace. Reduce the plan to a literal case like `run([3, 1, 9])` and assert the expected events so replay survives a generator change. Run the fixed case with `cargo test tests::lost_reply_and_late_duplicate -- --exact`.

As a negative control in a scratch copy, push the job unconditionally in `submit`. The fixed case fails at tick 7 with jobs `[20, 10, 10]` instead of `[20, 10]`. Restore the guard and rerun both tests.

This model permits one timeout per ID and one lost reply. Five events start in flight and each schedules at most one successor. The test fails on a budget overrun of 12 events or 12 ticks. Its progress check assumes later replies arrive. It covers one in-memory inbox over a single lifetime. Test restart recovery and real transport behavior separately.
