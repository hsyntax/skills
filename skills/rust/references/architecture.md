# Design for replaceable dependencies

## Find the existing implementation

Before writing a parser, trace a caller. Search for the input type, domain terms, invariant and tests. Check feature gates, `std`, workspace dependencies and the [crate guide](crates.md).

- **Reuse** — Compare ordering, malformed input, units, recovery and allocations. Use the existing API when the contracts agree.
- **Extend** — Add a missing operation where the rule lives. Test existing callers. Keep one production implementation.
- **Test** — A simple independent calculation can check the production algorithm. Keep it private to tests and say how it differs.

## Keep I/O at the edges

The [scores program](../examples/scores.md) reads JSON from stdin. Only `main` needs the terminal streams.

| Function | Responsibility |
|---|---|
| `main` | Lock stdin and stdout, report errors, set exit status |
| `run(input: impl Read, out: impl Write)` | Decode, rank, write and flush. Test with memory buffers and a [failing writer](../examples/failure-injection.md) |
| `top_three(scores: &[Score])` | Return ranked rows or a typed error. Test with a slice |

Read configuration, build the runtime and open connections at startup. Reuse clients and pools. Open files and map results to responses at the boundary.

For retries, let the policy choose a delay or stop. The driver calls the operation and timer. Run that same driver in tests to check delays, cleanup and attempt limits.

## Pick the smallest interface

Pass a value first, a closure for one operation, a trait for a protocol (`begin`, `apply`, `commit`). Define it beside the consumer with errors the consumer can handle. Avoid a global registry or a context carrying every dependency.

| Dependency | Pass | Test with |
|---|---|---|
| Config, environment, arguments | Typed values parsed once | Values built directly, or environment variables on a child CLI process |
| Time | One instant, or a clock / sleep function for repeated waits | Fixed instants or virtual time. Use one clock for all timers |
| Randomness | A decision, draw function or generator for sampling and jitter | Scripted draws or a seeded generator. Keep security-sensitive draws on the approved production source |
| File or stream | `&Path` at the filesystem boundary, `Read`, `BufRead` or `Write` inside | Byte slices, `Cursor`, `Vec<u8>`, short writers, a temporary directory for filesystem behavior |
| Network or storage | A closure or a narrow trait | `FnMut` to advance a failure script, memory for state, integration tests for the real adapter |
| Background work | Parent owns the handle, cancellation signal and result | Completion signals, a controlled executor or a small concurrency model |

## Choose the API from the call site

Sketch one caller and one test. Who owns the value? How long must the result live?

| Need | Write |
|---|---|
| Read or edit in place | `&[T]` for a view of a vector, array or inline storage. `&mut [T]` to edit. Reserve `&mut Vec<T>` for vector operations such as resizing |
| Borrow from an index | `fn lookup<'a>(index: &'a Index, key: &str) -> Option<&'a Entry>` lets the key expire immediately. Tie the result only to its owner |
| Reuse storage | Take a buffer or writer. Specify clear, append or overwrite, what remains on error and which views block reuse. The [reader](../examples/streaming.md) borrows only the output buffer for its result |
| Take ownership | Move the value into storage. Convert `impl Into<PathBuf>` once at the public edge. For fallible validation use `TryFrom` with a useful error |
| Call an operation | `FnOnce` at most once, `FnMut` repeatedly with mutable state, `Fn` through a shared reference. Require `Send`, `Sync` or `'static` only where needed |
| Known type in a hot loop | A generic parameter or argument-position `impl Trait` allows static dispatch. Keep heavily instantiated generic code small. Return-position `impl Trait` can hide one concrete iterator type |
| Runtime choice | Match an enum for a closed set. For an open set use a dyn-compatible trait, borrowed as `&dyn Trait` or owned as `Box<dyn Trait>`. Consider dispatch once per batch. Decide sharing separately |

Enforce invariants in constructors. Prefer operations and views to public fields. Check for accidental dependencies on storage crates, runtimes or internal errors in public signatures. Compile a small downstream caller to test borrow scopes, conversions and error handling.

## Library manners

What a caller can rely on without reading the source.

| Topic | Do | Check |
|---|---|---|
| Panics | Return an error for anything a caller's input or the environment can trigger. Keep `unwrap` / `expect` for invariants proven a few lines away, with a message stating the invariant. Index with `get` at trust boundaries | Tests may unwrap. A binary reports at `main` and sets the exit status |
| Docs | One sentence on what it does, then `# Errors`, `# Panics` and `# Safety` where they apply. A doctest for each public entry point | `cargo test --doc` runs them. `#![warn(missing_docs)]` in a published crate |
| Ignored results | `#[must_use]` on builders, guards and functions whose only effect is the return value | `Result` already warns. Add a message saying what to do with the value |
| Growth | `#[non_exhaustive]` on public error enums and config structs that will gain variants or fields | Callers need a wildcard arm or a constructor. Leave closed sets exhaustive so matches stay checked |
| Common traits | `Debug` on every public type. `Clone`, `PartialEq`, `Eq`, `Hash`, `Default` where they make sense. Errors implement `Display` and `std::error::Error` and are `Send + Sync + 'static` | Redact secrets in `Debug`. Compile `fn assert<T: Send + Sync>() {}` for types meant to cross threads |
| Versions | Treat a raised MSRV, a removed or non-additive feature, a new required trait bound and a changed public dependency type as breaking | [`cargo-semver-checks`](crates.md#tooling) before release. Re-export a dependency whose types appear in signatures |
| Global state | None on behalf of the caller: no global allocator, runtime, logger, rustls provider or thread pool in a library | Accept a handle or let the binary install it |

## Define the failure contract

What can the caller see on error? What can it retry? The owner joins tasks and closes resources on every exit. Use a fallible completion method for errors the caller must see. `Drop` cannot return them.

For insert-if-absent, reject a second insert and keep the first value. Run a [shared contract test](../examples/store-contract.md) against memory and the persistent adapter. Test real transaction isolation, platform paths and network framing separately.

Before retrying durable writes, define [publication and recovery](durability.md). Inject failures between writes and after commit before acknowledgement.
