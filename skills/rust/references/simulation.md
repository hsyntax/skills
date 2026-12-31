# Deterministic simulation and model checking

| Failure | Reproduce with | Limit |
|---|---|---|
| A call outlives its deadline | [Pause Tokio time](../examples/deadline.md) | Tokio timers in this runtime |
| Three timeouts skip backoff | [Script the replies and seed the jitter](../examples/deterministic-simulation.md) | Scripted histories |
| A retry races a late duplicate | [Queue loss, duplication and reordering](../examples/event-simulation.md) | Selected schedules, one tie break and bounded retries |
| Two threads claim one ticket | [Loom](../examples/model-checking.md#one-ticket-two-threads) | Instrumented synchronization and configured bounds |
| A duplicate issues a second credit | [Stateright](../examples/model-checking.md#two-jobs-and-repeated-deliveries) | Modeled transitions |

## Drive the real policy with a test environment

Lost acknowledgement? Commit the write, drop the reply, fire the timeout and redeliver the same request ID. Check that the retry ran and the store applied the write once.

1. Start fresh. Supply the clock, random draws, transport and storage. A hidden host clock, file or network read breaks replay.
2. Queue events by virtual time and sequence number. Advance to the earliest event. Break ties explicitly or try both orders. Bound steps, pending events and simulated time.
3. Check invariants after each event. At completion check the result and outstanding work. Drain late replies to catch delayed effects. Running out of steps before the required outcome is inconclusive.
4. Seed longer runs. Log the seed, initial state, faults, event order and first broken invariant. Reduce the trace to a short script. Replay from fresh state, verify the trace and keep the regression.

The [inbox example](../examples/event-simulation.md) simulates the network and timers. The real handler deduplicates. Compare its output with an independent list of first arrivals. To test the sender, drive its own timeout and retry logic from the queue.

**[Tokio virtual time](https://tokio.rs/tokio/topics/testing)** — Observe with `tokio::time::Instant`. A busy loop can prevent automatic advancement. Use a channel or barrier to wait until the task reaches the point under test. Test real sockets and OS scheduling separately.

## Check a model against reality

Start with the smallest state that can fail. Specify initial conditions, legal actions and transitions, including lost replies and duplicate delivery.

| Claim | Check |
|---|---|
| Safety | No reachable state issues two credits for one ID |
| Reachability | Some path actually retries after a lost reply |
| Liveness | Every accepted request eventually finishes under the stated delivery and scheduling assumptions. One success proves only reachability |

Break a transition in a scratch copy. If the checker still passes, look for a missing action, hidden state or weak invariant. Replay counterexamples through the production API. Compare visible effects at each step.

Report bounds, excluded operations and unfinished searches. The result covers only explored states and schedules. Test unmodeled I/O, persistence and interactions between processes separately.
