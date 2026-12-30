# Design for replaceable dependencies

## Find the existing implementation

Start with a real caller and trace the input to the code that owns the decision. Search for the domain term, its types, the invariant and existing tests. A parser may already live in a dependency or behind a feature. Inspect `std`, the workspace's dependencies and the [crate guide](crates.md) before adding a new implementation.

- If the existing API fits, use it. If it lacks one operation, extend the owner and test the existing callers.
- Compare contracts before reusing code. Check ordering, handling of malformed input, units, error recovery and allocation behavior. Two superficially similar functions can have different obligations.
- Keep one implementation of each production rule. A deliberately simple independent calculation is useful in tests. Keep it private to the tests and explain how it differs from the production algorithm.

## Keep I/O at the edges

Let the executable or request handler build the runtime, read configuration, open files and connections, and map the result to a response or exit status. For a long-lived service, initialize pools and clients once. Pass the necessary inputs to the code that makes decisions.

For example, the [scores program](../examples/scores.md) has three responsibilities.

1. `main` owns stdin, stdout, error reporting and exit status.
2. `run` decodes the input, calls the ranking function, writes the rows and flushes. It accepts any reader and writer, including in-memory buffers and a [failing writer](../examples/failure-injection.md).
3. `top_three` takes a slice and returns rows or a typed error. Its tests need no filesystem, clock, runtime or environment.

For workflows that alternate decisions and I/O, keep each transition explicit. A retry policy can decide whether to stop or how long to wait. Its driver calls the operation and timer. Keep the same driver in tests so delays, cleanup and attempt limits are exercised.

## Pick the smallest interface

| Dependency | Production input | Test replacement |
|---|---|---|
| Config, environment, arguments | Parse once into typed values at startup | Construct the values directly, or set variables on a child process for a CLI test |
| Time | Pass an instant for a single decision, a clock or sleep function for repeated waits | Fixed instants or virtual time. Keep all timers on the same clock |
| Randomness | Pass the decision, a draw function or a generator for sampling and jitter | Scripted draws or a seeded generator. Keep security-sensitive randomness on the approved production source |
| File or stream | `&Path` at the filesystem boundary, `Read`, `BufRead` or `Write` inside | Byte slices, `Cursor`, `Vec<u8>`, short writers, or a temporary directory for filesystem behavior |
| Network or storage | A closure for a single operation or a narrow trait for a related protocol | A scripted sequence for failures, an in-memory implementation for state, and an integration test for the real adapter |
| Background work | Parent owns the handle, cancellation signal and result | Explicit completion signals, a controlled executor or a small concurrency model |

Prefer a value before introducing a trait. Use `FnMut` when the operation needs to advance a script. A trait earns its place when several operations share a contract, such as beginning, applying and committing a transaction. Keep it near the consumer and express errors the consumer can act on. Avoid a global service registry or one context carrying every dependency.

## Define the failure contract

For each external operation, state what can become visible before an error, what can be retried, and who cleans up. Make the owner responsible for joining tasks and closing resources on all exits. Use an explicit fallible completion method when the caller must observe an error. A destructor cannot return a failure.

Test important adapter contracts on both the replacement and the real adapter. For example, a store that promises insert-if-absent should reject a second insert and retain the first value in both implementations. Exercise real transaction isolation, platform paths and network framing in dedicated integration tests. A fake can omit those behaviors without revealing it.
