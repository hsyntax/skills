# Close admission and drain accepted writes

Queue at most N waiting IDs plus one active write. Choose N > 0 from the backlog budget. Call `try_send` directly. Spawning a waiter per request defeats the bound.

- `Full(id)` → report overload or retry within the caller's budget.
- `Closed(id)` → stop submitting.

```sh
cargo new --lib outbox
cd outbox
cargo add tokio@1 --features macros,rt,sync
cargo add --dev tokio@1 --features time,test-util
```

Replace `src/lib.rs`. Send or drop the shutdown signal to request a stop. Prefer shutdown when both branches are ready. Close the receiver immediately, finish the **same pinned future** and drain every send accepted before closure.

```rust
use tokio::sync::{mpsc, oneshot};

/// Finish each accepted ID in order. On a write error, stop admission,
/// attempt the remaining IDs and return the first error.
pub async fn serve<E>(
    mut inbox: mpsc::Receiver<u32>,
    mut stop: oneshot::Receiver<()>,
    mut save: impl AsyncFnMut(u32) -> Result<(), E>,
) -> Result<(), E> {
    let mut outcome = Ok(());
    loop {
        let id = tokio::select! {
            biased;
            _ = &mut stop, if !inbox.is_closed() => {
                inbox.close();
                continue;
            }
            item = inbox.recv() => match item {
                Some(id) => id,
                None => return outcome,
            }
        };

        let write = save(id);
        tokio::pin!(write);
        let result = tokio::select! {
            biased;
            _ = &mut stop, if !inbox.is_closed() => {
                inbox.close();
                write.await
            }
            result = &mut write => result,
        };
        if let Err(e) = result {
            inbox.close();
            if outcome.is_ok() {
                outcome = Err(e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::time::{Duration, timeout};

    async fn within<F: Future>(op: F) -> F::Output {
        timeout(Duration::from_secs(1), op)
            .await
            .expect("worker stalled")
    }

    #[tokio::test(start_paused = true)]
    async fn overload_then_drain() {
        use mpsc::error::TrySendError::{Closed, Full};

        let (tx, inbox) = mpsc::channel(1);
        let (stop, signal) = oneshot::channel();
        let (release, mut gate) = mpsc::channel(1);
        let (started, mut events) = mpsc::channel(2);
        let (done, mut completed) = mpsc::channel(2);
        let worker = tokio::spawn(serve(inbox, signal, async move |id| {
            started.try_send(id).unwrap();
            if id == 1 {
                gate.recv().await.unwrap();
            }
            done.try_send(id).unwrap();
            Ok::<_, ()>(())
        }));

        tx.try_send(1).unwrap();
        assert_eq!(within(events.recv()).await, Some(1));
        tx.try_send(2).unwrap();
        assert_eq!(tx.try_send(3), Err(Full(3)));

        stop.send(()).unwrap();
        within(tx.closed()).await;
        assert_eq!(tx.try_send(3), Err(Closed(3)));
        release.try_send(()).unwrap();
        within(worker)
            .await
            .expect("worker panicked or was aborted")
            .expect("write failed");
        assert_eq!(within(events.recv()).await, Some(2));
        assert_eq!(within(events.recv()).await, None);
        assert_eq!(completed.try_recv(), Ok(1));
        assert_eq!(completed.try_recv(), Ok(2));
        assert!(release.is_closed());
    }

    #[tokio::test(start_paused = true)]
    async fn failure_preserves_accepted_work() {
        let (tx, inbox) = mpsc::channel(2);
        let (_stop, signal) = oneshot::channel();
        tx.try_send(1).unwrap();
        tx.try_send(2).unwrap();
        let mut attempted = Vec::new();
        let result = within(serve(inbox, signal, async |id| {
            attempted.push(id);
            Err(id)
        }))
        .await;
        assert_eq!(result, Err(1));
        assert_eq!(attempted, [1, 2]);
        assert!(tx.is_closed());
    }

    #[tokio::test(start_paused = true)]
    async fn idle_shutdown() {
        let (tx, inbox) = mpsc::channel(1);
        let (stop, signal) = oneshot::channel();
        drop(stop);
        let result = within(serve(inbox, signal, async |_| Err("unexpected write"))).await;
        assert_eq!(result, Ok(()));
        assert!(tx.is_closed());
    }
}
```

Run `cargo test`. Hold the first write, fill the queue and check overload. Request shutdown. Wait until the sender sees closure before releasing the write. Check the join, worker result, write order and handle release. Channels order events. The [paused clock](deadline.md) catches stalls.

In a scratch copy, replace `write.await` with `return outcome`. Expect the drain test to fail. Restore the branch and rerun.

Each write must eventually finish. Later IDs must stay valid after an error. Record per-ID failures if callers need them. Send or release every outstanding permit so draining can finish. Before enforcing a shutdown deadline, decide how to reconcile unfinished writes. Keep the task handle, await termination and check the result after aborting.
