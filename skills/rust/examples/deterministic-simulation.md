# Replay a retry schedule

Test one retry loop under three schedules. Succeed after three timeouts, stop on a permanent error, give up after four timeouts. Script responses and seed the jitter. [Tokio's paused clock](https://tokio.rs/tokio/topics/testing) advances when the runtime is idle.

```sh
cargo new --lib retries
cd retries
cargo add --dev tokio --features macros,rt,time,test-util
cargo add --dev rand_chacha@0.9
```

Replace `src/lib.rs`. Pass in a fresh future per attempt and a sleep function. Retry only operations safe to repeat.

```rust
use std::future::Future;
use std::io::{self, ErrorKind};
use std::time::Duration;

pub async fn retry<T, F, S>(
    mut attempt: impl FnMut() -> F,
    mut sleep: impl FnMut(Duration) -> S,
    mut jitter: impl FnMut() -> Duration,
) -> io::Result<T>
where
    F: Future<Output = io::Result<T>>,
    S: Future<Output = ()>,
{
    for delay in [10, 20, 40] {
        match attempt().await {
            Err(e) if e.kind() == ErrorKind::TimedOut => {
                sleep(Duration::from_millis(delay) + jitter()).await;
            }
            result => return result,
        }
    }
    attempt().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_chacha::ChaCha8Rng;
    use rand_chacha::rand_core::{RngCore, SeedableRng};
    use std::future::ready;
    use tokio::time::{Instant, sleep};

    #[tokio::test(start_paused = true)]
    async fn succeeds_on_fourth_attempt() {
        let seed = 494;
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let jitter = [(); 3].map(|_| u64::from(rng.next_u32() % 4));
        let mut draws = jitter.into_iter();
        let start = Instant::now();
        let mut calls = Vec::new();
        let result = retry(
            || {
                calls.push(start.elapsed().as_millis());
                ready(match calls.len() {
                    1..=3 => Err(ErrorKind::TimedOut.into()),
                    4 => Ok("saved"),
                    _ => panic!("unexpected attempt"),
                })
            },
            sleep,
            || Duration::from_millis(draws.next().expect("extra backoff")),
        )
        .await;

        let [a, b, c] = jitter.map(u128::from);
        let expected = [0, 10 + a, 30 + a + b, 70 + a + b + c];
        assert_eq!(calls, expected, "seed={seed} jitter={jitter:?}");
        assert_eq!(result.unwrap(), "saved");
    }

    #[tokio::test(start_paused = true)]
    async fn permanent_error_stops_immediately() {
        let mut calls = 0;
        let result = retry(
            || {
                calls += 1;
                ready(Err::<(), _>(ErrorKind::PermissionDenied.into()))
            },
            sleep,
            || panic!("a permanent error must not trigger backoff"),
        )
        .await;

        assert_eq!(result.unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert_eq!(calls, 1);
    }

    #[tokio::test(start_paused = true)]
    async fn stops_after_four_timeouts() {
        let start = Instant::now();
        let mut calls = 0;
        let result = retry(
            || {
                calls += 1;
                ready(Err::<(), _>(ErrorKind::TimedOut.into()))
            },
            sleep,
            || Duration::ZERO,
        )
        .await;

        assert_eq!(result.unwrap_err().kind(), ErrorKind::TimedOut);
        assert_eq!(calls, 4);
        assert_eq!(start.elapsed(), Duration::from_millis(70));
    }
}
```

Run `cargo test`. Replay with `cargo test tests::succeeds_on_fourth_attempt -- --exact` and the same lockfile. To reproduce a failure across generator changes, hard-code the three recorded jitter values and remove the generator setup.

In a scratch copy, change the last delay from 40 to 30. The fourth call arrives 10 ms early. Expect the schedule assertion to fail. Restore the delay.

Paused time controls timers in this task. Record delivery decisions to replay reordering or lost replies. For thread interleavings and shared memory races, use [Loom](model-checking.md).
