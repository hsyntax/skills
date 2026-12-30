# Bound concurrent operations before starting them

Process a lazy sequence with at most N operations active. Return the first observed error and drop unfinished work. This contract suits independent, cancellation-safe reads. A write that can commit before cancellation needs a reconciliation policy.

```sh
cargo new --lib batch
cd batch
cargo add futures-util@0.3
cargo add --dev tokio@1 --features macros,rt,sync
```

Replace `src/lib.rs`. Accept a positive limit because `try_for_each_concurrent` treats zero as unlimited. The parent polls the futures directly. They may borrow local data and no task handles are detached.

```rust
use futures_util::{TryStreamExt, stream};
use std::future::Future;
use std::num::NonZeroUsize;

pub async fn process<T, E, F, Fut>(
    items: impl IntoIterator<Item = T>,
    limit: NonZeroUsize,
    work: F,
) -> Result<(), E>
where
    F: FnMut(T) -> Fut,
    Fut: Future<Output = Result<(), E>>,
{
    stream::iter(items.into_iter().map(Ok))
        .try_for_each_concurrent(limit.get(), work)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use tokio::sync::oneshot;

    #[tokio::test]
    async fn limits_admission_and_drops_unfinished_work() {
        let (a, first) = oneshot::channel();
        let (b, second) = oneshot::channel();
        let (c, third) = oneshot::channel();
        let started = Cell::new(0);
        let job = process(
            [first, second, third],
            NonZeroUsize::new(2).unwrap(),
            |rx| {
                started.set(started.get() + 1);
                async move { rx.await.unwrap() }
            },
        );
        tokio::pin!(job);
        assert!(futures_util::poll!(&mut job).is_pending());
        assert_eq!(started.get(), 2);

        a.send(Ok(())).unwrap();
        assert!(futures_util::poll!(&mut job).is_pending());
        assert_eq!(started.get(), 3);

        b.send(Err("stop")).unwrap();
        assert_eq!(job.await, Err("stop"));
        assert!(c.is_closed());
    }

    #[tokio::test]
    async fn processes_each_input_on_success() {
        let seen = std::cell::RefCell::new(Vec::new());
        let output = &seen;
        process(1..=3, NonZeroUsize::new(2).unwrap(), |n| async move {
            output.borrow_mut().push(n);
            Ok::<_, ()>(())
        })
        .await
        .unwrap();
        let mut items = seen.into_inner();
        items.sort_unstable();
        assert_eq!(items, [1, 2, 3]);
    }
}
```

Run `cargo test`. The first test holds two operations pending, releases one slot and then fails another operation. Checking the last sender detects a receiver left alive after the error. No elapsed-time threshold is involved.

This limit applies per call. For several producers sharing a connection budget, also coordinate admission across calls with a shared pool or semaphore. Bound queued input and stored results separately. See [task ownership](../references/crates.md#tasks-and-cancellation) for ordered streams and spawned tasks.
