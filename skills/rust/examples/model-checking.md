# Explore interleavings and message deliveries

Use [Loom](https://docs.rs/loom/) to check two threads claiming a ticket in instrumented Rust. Use [Stateright](https://docs.rs/stateright/latest/stateright/trait.Model.html) to check repeated deliveries in a state model.

```sh
cargo new --lib claims
cd claims
cargo add --dev loom@0.7 stateright@0.31
```

## One ticket, two threads

Replace `src/lib.rs`. Test the real `claim` with Loom's atomic. Use it only inside `loom::model`. In larger projects, isolate the substitution behind a test configuration so ordinary tests keep the standard atomic.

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

Run `cargo test interleavings::exactly_one_winner -- --exact`. In a scratch copy, split the swap into a load and store. Return the negated old value. Both threads can read `false` before either stores. Expect two winners. Rerun to reproduce the failure, then restore the swap.

## Two jobs and repeated deliveries

Append this module to `src/lib.rs`. Deliver either ID at each step, in any order. Each job earns one credit even on repeated delivery.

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

Run `cargo test deliveries::credits_are_idempotent -- --exact`. `sometimes` requires a state with both jobs and a duplicate. `always` checks every visited state. In a scratch copy, increment credits before the guard. Expect a repeated ID to fail. Restore the guard and run `cargo test`.

Replay a failing action sequence against the implementation. Keep the regression. Report the search bounds on success. This model covers two IDs and up to three deliveries. Check persistence, restarts and progress under unbounded retries separately.
