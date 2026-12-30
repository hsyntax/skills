# Bound an async operation

Test a deadline with Tokio's [paused clock](https://tokio.rs/tokio/topics/testing). Keep the operation in the calling task so the deadline owns the underlying future. A retry loop can use this pattern when each attempt is safe to cancel.

```sh
cargo new --lib deadline
cd deadline
cargo add --dev tokio --features macros,rt,sync,time,test-util
```

Replace `src/lib.rs` with these tests.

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

Run `cargo test`. Both tests use virtual time. The second checks that the operation started and its sender was dropped without sending. The write before suspension survives timeout. Dropping a future does not roll back its effects.

This operation borrows `started`, so it can run inline without `'static` ownership. For a spawned task, passing its [`JoinHandle`](https://docs.rs/tokio/latest/tokio/task/struct.JoinHandle.html) by value to [`timeout`](https://docs.rs/tokio/latest/tokio/time/fn.timeout.html) detaches the task on expiry. Pass `&mut handle` to retain control, then [cancel and join the task](../references/crates.md#tasks-and-cancellation) on timeout.
