# Explore interleavings and message deliveries

These tests answer different questions. [Loom](https://docs.rs/loom/) explores executions of instrumented Rust code. [Stateright](https://docs.rs/stateright/latest/stateright/trait.Model.html) explores the states and transitions you describe.

```sh
cargo new --lib claims
cd claims
cargo add --dev loom@0.7 stateright@0.31
```

## One ticket, two threads

Replace `src/lib.rs` with this example. The test build uses Loom's atomic in the actual claim function. All uses of that test atomic must run inside `loom::model`. A larger project can put the substitutions behind a dedicated test configuration so ordinary tests still use the standard primitives.

```rust
#[cfg(test)]
use loom::sync::atomic::AtomicBool;
#[cfg(not(test))]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;

pub fn claim(taken: &AtomicBool) -> bool {
    !taken.swap(true, Ordering::SeqCst)
}

#[cfg(test)]
mod interleavings {
    use super::*;
    use loom::sync::Arc;
    use loom::thread;

    #[test]
    fn exactly_one_winner() {
        loom::model(|| {
            let taken = Arc::new(AtomicBool::new(false));
            let other = Arc::clone(&taken);
            let worker = thread::spawn(move || claim(&other));
            let local = claim(&taken);
            let remote = worker.join().unwrap();
            assert_ne!(local, remote);
            assert!(taken.load(Ordering::SeqCst));
        });
    }
}
```

Run `cargo test interleavings::exactly_one_winner -- --exact`. As a negative control in a scratch copy, split the atomic swap into a load followed by a store and return the negated old value. Both threads can then read `false` before either stores. Verify the assertion fails and restore the swap. Rerun the same small model to reproduce the failing schedule.

## Two jobs and repeated deliveries

Append this module to the same file. Each of three deliveries can carry either job ID, so duplicates and out-of-order deliveries are possible. A job earns exactly one credit regardless of how often it arrives.

```rust
#[cfg(test)]
mod deliveries {
    use stateright::{Checker, Model, Property};

    struct Jobs;

    #[derive(Clone, Debug, Default, Hash, PartialEq, Eq)]
    struct State {
        deliveries: u8,
        seen: [bool; 2],
        credits: u8,
    }

    impl Model for Jobs {
        type State = State;
        type Action = usize;

        fn init_states(&self) -> Vec<State> {
            vec![State::default()]
        }

        fn actions(&self, state: &State, actions: &mut Vec<usize>) {
            if state.deliveries < 3 {
                actions.extend([0, 1]);
            }
        }

        fn next_state(&self, state: &State, job: usize) -> Option<State> {
            let mut next = state.clone();
            next.deliveries += 1;
            if !next.seen[job] {
                next.credits += 1;
                next.seen[job] = true;
            }
            Some(next)
        }

        fn properties(&self) -> Vec<Property<Self>> {
            vec![
                Property::<Self>::always("one credit per job", |_, state| {
                    state.credits == state.seen.iter().filter(|&&seen| seen).count() as u8
                }),
                Property::<Self>::sometimes("both jobs and a duplicate", |_, state| {
                    state.deliveries == 3 && state.seen == [true, true]
                }),
            ]
        }
    }

    #[test]
    fn credits_are_idempotent() {
        Jobs.checker().spawn_bfs().join().assert_properties();
    }
}
```

Run `cargo test deliveries::credits_are_idempotent -- --exact`. The `sometimes` property catches an exploration that never reaches both jobs and a duplicate. The `always` property checks every visited state. In a scratch copy, move the credit increment above the guard. Expect a counterexample with a repeated ID. Restore the guard and run `cargo test`.

When a model fails, replay the reported action sequence against the real implementation and keep that regression. When it passes, report the limits of the search. This model covers two IDs and at most three deliveries. It makes no claim about persistence, restarts or progress under unbounded retries.
