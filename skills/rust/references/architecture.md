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

## Choose the API from the call site

Sketch one real caller and one test before changing the signature. Identify who owns each value, how long the result lives, and which choices the caller should be free to change.

| Caller's need | Design decision |
|---|---|
| Read data for the duration of a call | Accept a slice or a view. Let callers keep their `String`, `Vec`, array or inline storage. Accept `&mut [T]` for in-place changes and `&mut Vec<T>` only when the operation needs vector operations such as resizing |
| Keep part of the input | Return a view tied only to the data it references. For `fn lookup<'a>(index: &'a Index, key: &str) -> Option<&'a Entry>` a temporary key can expire immediately. Avoid one lifetime spanning the key, index and unrelated configuration |
| Reuse storage across calls | Accept a caller-owned buffer or writer. State whether the operation clears, appends or overwrites, what remains on error and whether retained views block the next call. The [reader](../examples/streaming.md) borrows only the output buffer |
| Transfer a value into storage | Accept the owner by value and move it in. For a convenience parameter like `impl Into<PathBuf>`, convert once at the public edge. Use `TryFrom` when validation can fail and expose a useful error |
| Inject one operation | Use `FnOnce` when the consumer invokes it at most once, `FnMut` for repeated calls that update state, or `Fn` for repeated calls through a shared reference. Add `Send`, `Sync` and `'static` only where the execution model requires each bound |
| Use a known implementation in a hot loop | A generic parameter or argument-position `impl Trait` allows static dispatch. Keep the generic layer small when many types instantiate it. Return-position `impl Trait` can hide a single concrete iterator type |
| Select a backend at runtime | Match an enum for a closed set. For open-ended implementations, use a dyn-compatible trait with `&dyn Trait` for a borrowed object or `Box<dyn Trait>` for ownership. Consider dispatch once per batch. Shared ownership is a separate decision |

Keep constructors responsible for invariants. Expose operations and views before public fields. Check that a public signature does not accidentally commit downstream users to a storage crate, runtime or internal error type. When changing a public API, compile a small consumer that exercises the intended borrow scopes, conversions and error handling.

## Define the failure contract

For each external operation, state what can become visible before an error, what can be retried, and who cleans up. Make the owner responsible for joining tasks and closing resources on all exits. Use an explicit fallible completion method when the caller must observe an error. A destructor cannot return a failure.

Test important adapter contracts on both the replacement and the real adapter. For example, a store that promises insert-if-absent should reject a second insert and retain the first value in both implementations. Exercise real transaction isolation, platform paths and network framing in dedicated integration tests. A fake can omit those behaviors without revealing it.

Use a [shared contract test](../examples/store-contract.md) to run the same assertions against memory and a persistent adapter. For durable writes, define the [publication and recovery protocol](durability.md) before adding retries. Include failures between writes and after commit but before acknowledgement.
