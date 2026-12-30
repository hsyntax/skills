# Close admission and drain accepted writes

A service saves independent IDs one at a time. Set a positive queue capacity from the permitted backlog. At capacity N, the worker owns at most N waiting IDs and one active write. Have producers call `try_send` directly. On `Full(id)`, return overload or retry within a caller budget. On `Closed(id)`, stop submitting. Spawning a waiting task per request moves the backlog outside the queue.

```sh
cargo new --lib outbox
cd outbox
cargo add tokio@1 --features macros,rt,sync
cargo add --dev tokio@1 --features time,test-util
```

Replace `src/lib.rs`. Sending or dropping the shutdown signal requests cancellation. Admission ends when the worker closes the receiver. A send that succeeds before closure still counts. Prioritize shutdown when both branches are ready. If shutdown arrives during a write, close admission immediately and await the **same pinned future** to completion.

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

Run `cargo test`. A gate holds the first write while a second fills the queue. The test observes overload, requests shutdown and waits for the sender to see closure before releasing the gate. It checks both the task join and the worker result, the order of completed writes and the release of channel handles. The [paused clock](deadline.md) turns stalls into deterministic failures. Channels establish the event order.

To check sensitivity, replace `write.await` with `return outcome` in a scratch copy. The drain test must fail. Restore the original branch and rerun.

This policy assumes each write eventually finishes and later IDs remain valid after an error. In production, record failures per ID if callers need individual outcomes. For a shutdown deadline, define how to reconcile unfinished writes before aborting. Keep the task handle, await termination and inspect the result. If producers use channel permits, require them to send or release every outstanding permit so draining can finish.
