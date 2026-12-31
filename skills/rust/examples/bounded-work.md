# Bound concurrent operations before starting them

Start at most N operations from a lazy input. On the first observed error, drop unfinished work. Use this for independent, cancellation-safe reads. Reconcile writes that might already have committed.

```sh
cargo new --lib batch
cd batch
cargo add futures-util@0.3
cargo add --dev tokio@1 --features macros,rt,sync
```

Replace `src/lib.rs`. Use `NonZeroUsize` because `try_for_each_concurrent` treats zero as unlimited. The parent polls each future directly. Futures can borrow local data. No task detaches.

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

Run `cargo test`. Hold two operations open. Release one and check that the third starts. Fail the second. The last sender must see its receiver close. No timing assumptions.

The limit applies per call. Share a pool or semaphore across producers that share a connection budget. Bound queued input and retained results separately. For ordered streams and spawned tasks, see [task ownership](../references/crates.md#tasks-and-cancellation).
