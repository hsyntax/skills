---
name: rust
description: Write, review, test, debug, optimize and ship Rust code. Use when a task touches `.rs` files, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, a Cargo workspace or crate, Rust dependencies or features, rustc or Clippy diagnostics, or Rust performance, concurrency and memory management.
---

# Rust

1. Read the nearest project instructions, `Cargo.toml`, workspace dependencies, `rust-toolchain.toml` if present, and CI. Preserve the edition, minimum supported Rust version (MSRV), target, feature set and runtime.
2. **Look for an existing implementation first.** Trace a caller and its tests. Search the workspace, `std`, existing dependencies and [available crates](references/crates.md). Extend the code that owns the behavior before introducing a second implementation.
3. **Keep I/O at the edges.** Put decisions in pure functions. Construct real clients, configuration and runtimes at entry points. Pass replaceable inputs for clocks, randomness, storage and transport. Prefer values, streams and closures before introducing a trait. See [architecture](references/architecture.md).
4. **Test the contract.** For a bug, reproduce it with a failing regression before fixing it. For a behavior change, cover success, failure and relevant boundaries, including visible side effects. Keep failures reproducible. Never weaken a test, hide a failure with retries or use a wall-clock sleep to guess when work is done.
5. **Verify the result.** Iterate with `cargo test -p PACKAGE FILTER` and `cargo check -p PACKAGE --all-targets`. Confirm the intended tests actually ran. [Finish](#finish) with the project's build and test matrix. Report any failures and unverified combinations.

For a new project use `cargo new NAME` or `cargo new --lib NAME`. For existing code use rust-analyzer's Go to Definition and Find All References, `rustup doc --std` for installed standard library docs and `cargo doc --no-deps --document-private-items` for local APIs.

For a working starting point, follow the [streaming library](examples/streaming.md) into a [file CLI](examples/file-cli.md), build an [HTTP service](examples/http.md), or [bound concurrent operations](examples/bounded-work.md). Each includes tests.

## Choose tests by risk

Use the [testing guide](references/testing.md) to choose the smallest checks that can expose the failure. Keep minimized inputs and failing schedules as fast regressions.

| Risk | Worked example |
|---|---|
| Optimization changes results | [Property testing](examples/property-testing.md) compares the [top-three algorithm](examples/scores.md) with a full sort using `proptest` |
| A hot path starts allocating or a record grows | [Inline storage](examples/inline-storage.md) checks allocation counts, spill behavior and layout, then compares `SmallVec` and `Vec` with Criterion |
| Partial or failed I/O | [Failure injection](examples/failure-injection.md) checks accepted bytes and propagates a failed flush |
| Deadline or retry behavior | [Paused time](examples/deadline.md) verifies cancellation. [Deterministic simulation](examples/deterministic-simulation.md) controls responses, jitter and time |
| Unexpected input shapes | [Fuzzing](examples/fuzzing.md) runs a bounded `cargo-fuzz` target against an independent calculation and replays an input |
| Lost replies and reordered deliveries | [Event simulation](examples/event-simulation.md) replays a seeded schedule with duplicate and lost messages |
| An accepted job disappears after restart | [Store contracts](examples/store-contract.md) exercise the same guarantees against memory and SQLite. Check [crash recovery](references/durability.md) |
| Overload or cancellation strands work | [Shutdown](examples/shutdown.md) checks queue limits, draining and cleanup |
| Concurrent access or protocol state | [Model checking](examples/model-checking.md) explores thread interleavings with Loom and duplicate deliveries with Stateright |

For simulations and models, assert that the interesting state was reached, record decisions for replay and state the limits of the search. See [simulation and model checking](references/simulation.md).

## Write this

| Intent | Rust |
|---|---|
| Borrow text, bytes, a sequence, a path | `&str`, `&[u8]`, `&[T]`, `&Path` |
| Store or transfer ownership | `String`, `Vec<u8>`, `Vec<T>`, `PathBuf` |
| Read, mutate, consume | `&self`, `&mut self`, `self` and `.iter()`, `.iter_mut()`, `.into_iter()` on an owned collection |
| Inspect an optional owner | `opt.as_ref()`, `opt.as_deref()`, `if let Some(v) = …` |
| Handle absence | `let Some(v) = value else { return Ok(None) };` for a fallible lookup, `value.ok_or(Error::Missing)?` for a required value |
| Move out through a mutable borrow | `slot.take()` for `Option`, `std::mem::take(buf)` for a default replacement, `std::mem::replace(slot, next)` otherwise |
| Count in one lookup | `*counts.entry(key).or_insert(0) += 1;` for bounded counts |
| Parse and propagate | `s.parse::<u64>()?`, `items.map(parse).collect::<Result<Vec<_>, _>>()?`, `opt.map(parse).transpose()?` |
| Encode an invariant | Private fields, a newtype with `TryFrom`, `NonZeroUsize`, or an enum with data per variant |
| Convert | `as_*` for a cheap view, `to_*` for a conversion that may allocate, `into_*` for consumption. Implement `From` for infallible conversions |
| Expose an API | Items and fields start private. Use `pub(super)` or `pub(crate)` for internal sharing and `pub` for callers outside the crate |

Prefer domain names, short module-qualified paths and exhaustive matches on closed enums. Derive traits when their semantics match the domain. Document ordering, units, errors, panics and cancellation where callers need them.

## Ownership and failure

[Design the API around its callers](references/architecture.md#choose-the-api-from-the-call-site). Tie output lifetimes only to the owner of the returned data. Choose static or dynamic dispatch from the workload and leave storage choices private.

- By-value arguments move unless the type is `Copy`. Borrow for inspection. Return an owned value when the input owner is local. A lifetime annotation cannot extend storage. Use `Cow<'_, str>` when unchanged text can borrow and transformed text must own.
- Reach for `Box<T>` for indirection, `Rc<T>` for shared ownership on one thread and `Arc<T>` across threads. `Arc` alone gives no synchronized mutation. Split disjoint borrows with `split_at_mut` or `iter_mut`. Keep lock guards in a short lexical block.
- Use `Option<T>` for expected absence, `Result<T, E>` for failure and `Result<Option<T>, E>` for fallible lookup. Preserve the source error. Match only the condition you can recover from. A missing file may select defaults while a permission error should surface.
- Use a typed error when callers branch on the cause. `?` can convert errors through `From`. Add operation and path context at the boundary that knows them. Reserve `expect` for a proven invariant and state why it holds.
- Keep safe Rust as the default. At an existing unsafe boundary, identify the preconditions, explain how the caller meets them, and exercise the safe interface on boundary inputs. Review [unsafe invariants, FFI, build dependencies and TLS](references/safety.md) when crossing those boundaries.

## Everyday standard library

| Need | Start here |
|---|---|
| Slices and text | `xs.get(i)`, `xs.get(start..end)`, `s.get(start..end)`, `s.split_once(',')`, `s.lines()`, `s.char_indices()`. String offsets are bytes and both ends must be UTF-8 boundaries |
| Binary data | `Vec::with_capacity(n)`, `extend_from_slice`, `u32::from_le_bytes`, `n.to_be_bytes()`, `str::from_utf8(bytes)?` to borrow, `String::from_utf8(vec)?` to consume |
| Numeric bounds | `usize::try_from(n)?`, `a.checked_add(b).ok_or(Error::Overflow)?`. Specify overflow behavior for both debug and release |
| Collections | `HashMap` for lookup, `BTreeMap` for sorted keys, `VecDeque` for queues. Sort output with an explicit tie break. Hash iteration order is unspecified |
| CLI and paths | `std::env::args_os().skip(1)`, `var_os`, `Path::join`, `std::fs::read` or `read_to_string`. Keep OS strings intact until display |
| Streams | `BufRead` and `Write`, `stdin().lock()`, `stdout().lock()`, `read_exact`, `write_all`, `writeln!(out, …)?`. Explicitly `flush()?` buffered output when failure matters |
| Processes | `Command::new(program).args(args).output()?` captures output. Check `output.status.success()` separately. Reap spawned children |
| Time | `Instant` for elapsed time, `SystemTime` for wall time, `Duration` for nonnegative spans. Check the sign before converting a signed duration |

## Performance defaults

1. **Apply on every implementation.** Compute only the output callers need. Borrow slices, avoid unnecessary clones and intermediate collections, prefer contiguous storage, reuse buffers and batch I/O. Reserve from bounded estimates. Bound in-flight work, reuse clients and pools, and merge local results to avoid locking per item.
2. **Choose storage from the data.** Consider these options during design. Reuse existing dependencies and keep representation choices behind slice-based APIs. Check the [selection guide](references/data-structures.md) for capacity, lifetime and memory tradeoffs.
3. **Require profiling evidence.** Measure a release baseline before changing hashers, allocators, locks or thread pools, forcing inlining, or introducing explicit SIMD, lock-free algorithms or unsafe code. Verify correctness and portability separately. Compare identical workloads and keep only demonstrated improvements.

| Data shape | First candidates |
|---|---|
| Fixed length, hard limit, or usually short with occasional growth | `[T; N]` for fixed length, `ArrayVec` with checked insertion for a hard limit, `SmallVec` for inline storage with heap spill. Use `Vec` for unpredictable growth |
| Finished sequence, usually borrowed text, or many short owned strings | `Box<[T]>`, `Cow<'_, str>`, or `CompactString` respectively. Consider interning repeated names with a shared lifetime |
| Framed or shared bytes | Parse borrowed slices or offsets. Use `BytesMut` for receive buffers and `Bytes` for shared immutable frames |
| Dense IDs, reused slots, packed flags or phase-local objects | Typed indices into `Vec<T>`, `slotmap`, `bitvec`, or a `bumpalo` arena respectively |

When allocation or layout is part of the contract, [test the budget](references/allocation-testing.md) at the common size and the first spill. Measure CPU time and peak memory independently. See [performance decisions](references/performance.md) for comparisons.

## Choose the runtime and libraries

Reuse the workspace stack. For a new project, choose each dependency when its workload appears.

| Need | Start with |
|---|---|
| CLI, local files, sequential processing | Synchronous `std` I/O. Use `clap` for a structured CLI and `serde` with `serde_json` for typed JSON |
| Many concurrent network operations | [Tokio](https://docs.rs/tokio/) with the features used by the application. Use `reqwest` for HTTP clients, `axum` for servers and `tracing` for structured events |
| CPU-heavy independent batches | Compare a sequential iterator with [Rayon](https://docs.rs/rayon/) on representative inputs. Keep CPU work off async executor threads |
| Byte search | [`memchr`](https://docs.rs/memchr/) for delimiters and `memchr::memmem::Finder` for repeated substring searches |
| Typed errors and application context | `thiserror` for domain errors and `anyhow` at application boundaries when callers only report the error |

See [crate selection](references/crates.md) and [task ownership and cancellation](references/crates.md#tasks-and-cancellation).

## Build and measure

Use the [Cargo guide](references/cargo.md) for workspace changes, feature combinations, MSRV, cross-compilation and release checks. Reproduce the actual consumer configuration before widening features or updating dependencies.

Use `cargo build -p PACKAGE --timings` to investigate slow builds. Build shipping binaries with `cargo build --release -p PACKAGE --bin NAME` or the project's production profile. Run the binary directly when timing it. Match deployment features and target. Benchmark [profile changes](references/performance.md#build-profiles) individually before keeping them. For services, [measure under load](references/performance.md#measure-under-load) through saturation and recovery.

## Diagnose before changing the API

Run `rustc --explain E0382` with the reported code. Start with the first error and the spans for the original move, borrow or trait bound.

| Symptom | Inspect first |
|---|---|
| E0382, E0507 | Which call consumes the value? Borrow it, move it once at the end, or extract it with `take` |
| E0499, E0502 | Find the last use of the first borrow. Shorten its scope, use the entry API, or separate reading from mutation |
| E0515, E0716 | Bind a temporary owner for local use. Return owned data if the owner cannot outlive the function |
| E0277, E0599 | Check receiver type, trait imports, bounds, enabled features and duplicate crate versions with `cargo tree -d` |
| Future isn't `Send` | Find the value live across `.await`. Finish guarded work in a block or transfer owned data before spawning |

When code compiles but behaves poorly, check [common traps](references/traps.md) for accidental copies, quadratic scans, silent data loss, contention and cancellation. Reproduce the symptom before choosing a fix.

## Finish

Follow CI. For a typical workspace with compatible default features run these from the root.

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

- Use `-p PACKAGE` to narrow the loop. `cargo test -p PACKAGE --test TARGET FILTER` selects an integration test binary. Use `cargo test -p PACKAGE -- --list` to check names. Filters match names, so use `cargo tree --workspace -i PACKAGE` to find downstream packages to test after API changes. Keep [doctests](https://doc.rust-lang.org/cargo/commands/cargo-test.html) in the finish run.
- Exercise the changed path in the built executable. Use `--locked` when the project requires a fixed lockfile. Test supported feature combinations separately, especially minimal builds and mutually exclusive backends.
- Run release tests for optimization-sensitive code. Run the relevant property, fault, simulation, fuzz or model checks and report their scope. Keep unit tests beside private logic and integration tests in `tests/`.
- For performance changes, report the baseline, workload, correctness checks and observed tradeoffs. Run any allocation, layout and benchmark regression checks that cover the change.
