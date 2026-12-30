# Deterministic simulation and model checking

Start with a concrete failure question. Which decisions can change the result? Who owns those decisions? What observation would show the system is wrong?

| Question | Method | Limit |
|---|---|---|
| Does an operation stop at its deadline? | [Paused Tokio time](../examples/deadline.md) | Controls Tokio timers in that runtime |
| Do retries respect backoff after three timeouts? | [Scripted responses and seeded jitter](../examples/deterministic-simulation.md) | Checks the event histories supplied |
| Can a retry race with a late duplicate? | [Seeded event simulation](../examples/event-simulation.md) runs the inbox handler under loss, duplication and reordering | Checks selected schedules with one tie break and bounded retries |
| Can two threads both claim a ticket? | [Loom](../examples/model-checking.md#one-ticket-two-threads) | Explores executions using the instrumented synchronization primitives and configured bounds |
| Can a duplicate message issue an extra credit? | [Stateright](../examples/model-checking.md#two-jobs-and-repeated-deliveries) | Checks the transition system you modeled |

## Drive the real policy with a test environment

1. Inject the clock, random draws, transport and storage operations used by the policy. Begin each case with fresh state. A hidden call to the host clock, filesystem or network breaks replay.
2. Start with a short script. Make the important event unavoidable. For an ambiguous acknowledgement, deliver a write to the store, drop its reply, let the caller time out, and redeliver the same request ID.
3. If ordering matters, queue events with a virtual timestamp and stable sequence number. Pick the earliest event and advance directly to it. For simultaneous events either specify a tie break or enumerate both orders. Use an explicit budget for steps, outstanding events and simulated time.
4. After each event check safety, such as at most one credit per request ID. Check reachability separately, such as observing the dropped reply and the retry. At completion check the promised result and outstanding work. Exhausting a budget before the required outcome is inconclusive.
5. For broader coverage, generate schedules with a seeded generator. Log the seed, initial state, fault choices, event order and first failed invariant. Reduce a failure to a short literal script and keep it as a regression. Rerun from fresh state and verify the same trace.

In the [inbox example](../examples/event-simulation.md), the network and timers belong to the simulator. The real handler owns deduplication. Check its public output against an independent list of first arrivals. Drain events after the first success to expose delayed side effects. When the sender itself is under test, drive its real timeout and retry decisions through the same queue.

With [Tokio virtual time](https://tokio.rs/tokio/topics/testing), use `tokio::time::Instant` for observations. A busy loop can prevent automatic advancement. Synchronize on a channel or barrier before triggering the next event when the task must first reach a known point. Use a separate integration test for real sockets and OS scheduling.

## Check a model against reality

- State the initial conditions, legal actions, transition rules and invariants. Include failure transitions such as duplicate delivery or lost acknowledgement. Keep the smallest state that can exhibit the suspected error.
- Distinguish **safety** (a forbidden state never occurs), **reachability** (a state occurs on some path) and **liveness** (a required outcome eventually occurs under stated assumptions). Reaching success once cannot establish liveness.
- Check a deliberately broken transition in a scratch copy. If the checker still passes, look for missing actions, unobserved state or an invariant too weak to distinguish the failure.
- Replay counterexamples through the production API. For an abstract protocol, compare visible effects after each transition with those of the real implementation. Explain any difference between modeled actions and operations the implementation can perform.
- Report bounds, excluded events and incomplete exploration. A successful search applies to the modeled states and schedules. Keep separate tests for unmodeled I/O, persistence and multi-process behavior.
