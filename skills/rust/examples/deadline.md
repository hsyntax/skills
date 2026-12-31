# Bound an async operation

Set a five-second deadline with [Tokio's paused clock](https://tokio.rs/tokio/topics/testing). Pass the operation directly to `timeout` so expiry drops the future. Retry only cancellation-safe attempts.

```sh
cargo new --lib deadline
cd deadline
cargo add --dev tokio --features macros,rt,sync,time,test-util
```

Replace `src/lib.rs`.

```rust
#[cfg(test)]
mod tests {
    use std::time::Duration;
    use tokio::sync::oneshot;
    use tokio::time::{sleep, timeout};

    const LIMIT: Duration = Duration::from_secs(5);

    #[tokio::test(start_paused = true)]
    async fn returns_the_result_before_the_deadline() {
        let result = timeout(LIMIT, async {
            sleep(Duration::from_secs(1)).await;
            42
        })
        .await;

        assert_eq!(result.unwrap(), 42);
    }

    #[tokio::test(start_paused = true)]
    async fn deadline_drops_the_pending_operation() {
        let (done, mut receiver) = oneshot::channel();
        let mut started = false;
        let operation = async {
            started = true;
            sleep(Duration::from_secs(60)).await;
            done.send(()).unwrap();
        };

        assert!(timeout(LIMIT, operation).await.is_err());
        assert!(started);
        assert_eq!(
            receiver.try_recv(),
            Err(oneshot::error::TryRecvError::Closed)
        );
    }
}
```

Run `cargo test`. At one virtual second, expect `42`. At timeout, expect a closed channel and `started == true`. Dropping the sender leaves the earlier write intact.

The inline future borrows `started` without a `'static` bound. Passing a spawned task's [`JoinHandle`](https://docs.rs/tokio/latest/tokio/task/struct.JoinHandle.html) by value to [`timeout`](https://docs.rs/tokio/latest/tokio/time/fn.timeout.html) detaches it on expiry. Pass `&mut handle`, then [cancel and join the task](../references/crates.md#tasks-and-cancellation).
