---
name: rust
description: Write, review, test, debug, optimize and ship Rust code. Use when a task touches `.rs` files, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, a Cargo workspace or crate, Rust dependencies or features, rustc or Clippy diagnostics, or Rust performance, concurrency and memory management.
---

# Rust

- **Project** — Read the local instructions, `Cargo.toml`, `rust-toolchain.toml` and CI. Keep the edition, minimum supported Rust version (MSRV), target, features and runtime.
- **Before coding** — Trace a caller and its tests. Check the workspace, `std` and [existing crates](#already-exists). Extend the existing implementation first.
- **Tests** — Before fixing a bug, make a regression test fail for the expected reason. Keep the test. Cover success, failure, boundaries and side effects.
- **Inner loop** — Edit, run `cargo test -p PACKAGE FILTER`. Check that the test ran. Type errors → `cargo check -p PACKAGE --all-targets`.
- **Finish gate** — Run the [project checks](#finish) once at the end. Report failures and gaps.

## Before each task

After reading each request, match its risks below. Before the first edit, including tests, read the linked sections that apply. Reuse sections already in context. Check again for each independent task. Skip unrelated guides.

| If the change involves | Read |
|---|---|
| A new crate, binary or service | [Fast defaults](references/defaults.md), [worked example](examples/fast-defaults.md) |
| A dependency choice, shared state or a wire format | [Crates](references/crates.md) |
| A public library API | [Library manners](references/architecture.md#library-manners) |
| Collections, caches or memory limits | [Storage and output size](references/data-structures.md#size-the-output), [allocation checks](references/allocation-testing.md#enforce-a-hot-path-budget) |
| Throughput, latency or a hot path | [Performance](references/performance.md) |
| Parsing or streaming records, partial I/O | [Streaming](examples/streaming.md), [failure injection](examples/failure-injection.md) |
| Concurrency, scheduling or cancellation | [Simulation](references/simulation.md), [bounded work](examples/bounded-work.md), [shutdown](examples/shutdown.md) |
| Unsafe code, FFI or trust boundaries | [Safety](references/safety.md) |
| Request retries, duplicate requests, idempotency, rollback or transactions | [Request identity and recovery](references/durability.md#test-request-identity), [store contract](examples/store-contract.md) |

## Write this

| Write | When |
|---|---|
| `&str`, `&[u8]`, `&[T]`, `&Path` | Borrow text, bytes, a sequence, a path |
| `String`, `Vec<u8>`, `Vec<T>`, `PathBuf` | Keep or transfer ownership |
| `&self`, `&mut self`, `self` | Read, mutate, consume |
| `opt.as_ref()`, `opt.as_deref()` | Borrow an optional value |
| `let Some(v) = value else { return Ok(None) };` | Absence is a valid result |
| `value.ok_or(Error::Missing)?` | Absence is an error |
| `slot.take()`, `std::mem::take(buf)`, `std::mem::replace(slot, next)` | Move out of `&mut`, leaving `None`, a default or `next` |
| `*counts.entry(key).or_insert(0) += 1;` | Count in one lookup (bounded count) |
| `items.map(parse).collect::<Result<Vec<_>, _>>()?` | Stop at the first error |
| `opt.map(parse).transpose()?` | Parse an optional field |
| `TryFrom`, `NonZeroUsize`, a newtype with private fields | Check an invariant on entry |

## Everyday `std`

| Need | Use |
|---|---|
| Text | `s.get(start..end)`, `split_once`, `lines`, `char_indices`. Byte offsets, UTF-8 boundaries |
| Bytes | [`bytes.split_once(\|&b\| b == b'=')`](references/data-structures.md#bytes-buffers-and-search) (1.101+), `extend_from_slice`, `u32::from_le_bytes`, `n.to_be_bytes()`, `str::from_utf8(bytes)?` (borrow), `String::from_utf8(vec)?` (own) |
| Bounds | `xs.get(i)`, `usize::try_from(n)?`, `a.checked_add(b).ok_or(Error::Overflow)?` |
| Collections | `HashMap` for lookup (unordered), `BTreeMap` for sorted keys, `VecDeque` for queues. Specify tie breaks |
| CLI | `std::env::args_os()`, `Path::join`, `std::fs::read` / `read_to_string`. Keep OS strings intact until display |
| Streams | `BufRead`, `stdin().lock()`, `stdout().lock()`, `read_exact`, `write_all`, `writeln!(out, …)?`. Check buffered writes with `flush()?` |
| Processes | `Command::new(program).args(args).output()?`, then check `output.status.success()`. Reap children |
| Time | `Instant` (elapsed), `SystemTime` (wall), `Duration` (nonnegative) |

## Already Exists

Reuse workspace dependencies and features.

- **CLI and data** — `clap`, `serde` + `serde_json` ([borrow from the input](references/defaults.md#decode-without-copying)), `memchr` (byte search), `memchr::memmem::Finder` (repeated substring search).
- **I/O** — `std::io` for files and sequential work. Tokio for concurrent network I/O, `reqwest` (client), `axum` (server), `tracing` (events).
- **CPU** — Rayon or `std::thread::scope` for independent chunks. Keep CPU-heavy work off async executors.
- **Shared state** — `LazyLock` / `OnceLock` (initialize once), [`arc-swap`](references/crates.md#shared-state) (read-mostly snapshot), `Mutex` for short critical sections.
- **Bytes as structs** — `from_le_bytes` for a field, [`zerocopy` or `bytemuck`](references/crates.md#bytes-and-wire-formats) for a record. Both come before `unsafe`.
- **Errors** — [Rollback](examples/stdlib.md#roll-back-a-partial-append) with `std::mem::DropGuard` (1.100+). `thiserror` for typed errors, `anyhow` where the app only reports them.

## Ownership

- **I/O at the edges** — Build clients and runtimes at entry points. Keep decisions pure. Pass in replaceable clocks, randomness, storage and transport.
- **Borrowing** — Tie returned borrows to their owner. Return owned data from local buffers. `Cow<'_, str>` to allocate on change. `split_at_mut` / `iter_mut` for disjoint borrows.
- **Sharing** — `Box<T>` for indirection, `Rc<T>` on one thread, `Arc<T>` across threads. `Arc` alone doesn't synchronize mutation. A non-`Sync` field used only through `&mut` → [`SyncView`](references/data-structures.md#parallel-work-and-synchronization) (1.101+).
- **Failure** — `Option<T>` (absence), `Result<T, E>` (failure), `Result<Option<T>, E>` (fallible lookup). Preserve the source. Add context at the boundary.

## Naming

`as_*` for a cheap view, `to_*` for conversion, `into_*` for consumption, `From` for infallible conversions. Private by default. `pub(super)` / `pub(crate)` for internal APIs.

## Performance

- **New code** — Apply the [fast defaults](references/defaults.md) without a benchmark: release profile, allocator for server binaries, hasher by key trust, borrowed decoding, multi-thread runtime for servers, workspace lints.
- **Existing project** — Keep its profile, allocator, hasher, runtime and locks. Change one for a stated reason and say so.
- **Default** — Borrow slices, skip needless clones and collections, reuse buffers, batch I/O. `Vec::with_capacity(n)` for a bounded output estimate. Bound in-flight work. Reuse clients and pools.
- **Count work** — Before accelerating a hot loop, look for [work amplification](references/performance.md#measure-work-amplification): bytes processed per byte returned, calls per logical operation, repeated passes over the same input.
- **Storage** — Fixed length → `[T; N]`, hard limit → `ArrayVec` (checked insert), usually short → `SmallVec` (heap spill), unpredictable growth → `Vec`. Test the common size and first spill.
- **Measure first** — Only for changes that cost safety, portability or complexity: `unsafe`, SIMD, lock-free structures, custom pools, forced inlining, `target-cpu=native`, PGO. Take a release baseline, compare identical workloads and check correctness.

## Pitfalls

- A test filter can match zero tests and still exit 0. Check names with `cargo test -p PACKAGE -- --list`. Never weaken assertions, retry until green or guess completion with sleeps.
- One error can mask another. Test each bound separately.
- `&'a str` fields reject JSON strings with escapes. Borrow with [`Cow<'a, str>`](references/defaults.md#decode-without-copying).
- Library code returns errors on caller-reachable paths. Keep `unwrap` / `expect` for proven invariants and tests. See [library manners](references/architecture.md#library-manners).
- Default to safe Rust. Document unsafe preconditions, justify each call and test the safe interface. Let [lints](references/defaults.md#lints) catch what a reviewer forgets.
- Start at the first error and its spans. `rustc --explain E0382` for moves. More [pitfalls](references/traps.md).

| Diagnostic | Check |
|---|---|
| E0382, E0507 | Which call consumes the value? Borrow, move on last use or use `take` |
| E0499, E0502 | Last use of the first borrow. Shorten its scope or use the entry API |
| E0515, E0716 | Owner of the result. Bind the temporary or return owned data |
| E0277, E0599 | Receiver, trait imports, bounds, features, duplicate versions (`cargo tree -d`) |
| Future isn't `Send` | Values live across `.await`. Drop guards in a block before awaiting |

## Cargo

| Need | Command |
|---|---|
| New binary / library | `cargo new NAME` / `cargo new --lib NAME` |
| Local API | rust-analyzer, `rustup doc --std`, `cargo doc --no-deps --document-private-items` |
| Integration test | `cargo test -p PACKAGE --test TARGET FILTER` |
| Downstream packages | `cargo tree --workspace -i PACKAGE` |
| Slow build | `cargo build -p PACKAGE --timings` |
| Shipping binary | `cargo build --release -p PACKAGE --bin NAME` or the production profile |

## Finish

Follow CI. For compatible defaults, run these at the workspace root.

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Keep doctests. Use `--locked` where required. Run the tests and benchmarks that cover the change. Exercise changed binaries and supported feature combinations. Test optimized paths in release. Time the shipping binary directly. Report the workload, baseline and tradeoffs when optimizing.

## Where to read next

Pick the smallest test that exposes the risk. Keep minimized failures. For simulations and models, assert the state was reached, save the trace and report the bounds.

| Need | Read |
|---|---|
| A project | [Library](examples/streaming.md), [CLI](examples/file-cli.md), [HTTP](examples/http.md) |
| API design, replaceable dependencies | [Architecture](references/architecture.md) |
| Dependencies, tooling, MSRV | [Crates](references/crates.md), [Cargo](references/cargo.md) |
| Property tests, failure injection, fuzzing | [Testing](references/testing.md) |
| Deadlines, deterministic replay, model checking | [Simulation](references/simulation.md) |
