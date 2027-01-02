# Choosing a crate

Reuse workspace choices. [Add a dependency](#add-a-dependency) for a missing capability, and prefer a maintained crate to a hand-written parser, cast or lock-free structure. New crates start from the [fast defaults](defaults.md).

## Common Rust APIs

| Need | Use | Check |
|---|---|---|
| Typed errors | Enum + [`thiserror`](https://docs.rs/thiserror/) for `Error`, `Display` and conversions | `#[from]` for one source. Same source type for two operations → separate variants, `map_err` and `#[source]` |
| CLI or job diagnostics | [`anyhow::Context`](https://docs.rs/anyhow/) | Include paths and operations, omit secrets. Keep recoverable errors typed |
| Replaceable dependencies | Value for fixed time, `FnMut` for one operation, `Read` / `Write` for streams, small trait for a protocol | Test with `&[u8]`, `Vec<u8>`, `Cursor` for seeking, [`tempfile`](https://docs.rs/tempfile/) for real files. [`cap-std`](https://docs.rs/cap-std/) for directory-relative authority |
| Rollback | Existing resource guard, [`std::mem::DropGuard`](../examples/stdlib.md#roll-back-a-partial-append) (1.100+), [`scopeguard`](https://docs.rs/scopeguard/) on older Rust | Arm before the first fallible operation. On success call `DropGuard::dismiss(guard)` for the standard guard. Panic-only guards miss `Err` |
| Inline storage | [`smallvec`, `arrayvec`, `compact_str`](data-structures.md#sequences-and-text) | Common and worst lengths, size per owner |
| Arenas, handles, packed flags | [`bumpalo`, `slotmap`, `bitvec`](data-structures.md#ids-maps-and-lifetimes) | Destructors, stale indices, bit order |
| Insertion order | [`indexmap::IndexMap`](https://docs.rs/indexmap/latest/indexmap/map/struct.IndexMap.html), `IndexSet` | `shift_remove` keeps order. `swap_remove` moves the last entry. Sorted keys → `BTreeMap` |
| Buffers and search | [`bytes`, `memchr`](data-structures.md#bytes-buffers-and-search) | Backing buffer lifetime, repeated search setup |
| Hashing | [`rustc-hash` or `foldhash`](defaults.md#hasher) for keys the program controls, `std` for keys a client can insert | Collision exposure. One type alias per map |
| Contended locks | [`parking_lot`](data-structures.md#parallel-work-and-synchronization) after measuring | Compare with `std`. Review panic recovery |
| JSON | [`serde` + `derive`](https://serde.rs/derive.html), [`serde_json`](https://docs.rs/serde_json/) | `from_slice`, `to_writer`. [Borrow with `Cow`](defaults.md#decode-without-copying). Validate with `#[serde(try_from = "…")]` or convert a wire struct. [Parse scores](../examples/scores.md) |
| CLI | [`clap` + `derive`](https://docs.rs/clap/latest/clap/_derive/_tutorial/index.html), `Parser`, `Subcommand` | `PathBuf` for paths. Test `try_parse_from` with program name at index zero. Include invalid arguments |
| Dates, RFC 3339 | [`time`](https://docs.rs/time/) + `parsing` or `formatting` | Offsets lack daylight saving rules. Use the project's zone database for civil scheduling |
| Logs and secrets | [`tracing`](https://docs.rs/tracing/) events and spans, `tracing-subscriber` at startup, [`secrecy`](https://docs.rs/secrecy/) | Select fields explicitly. Skip sensitive arguments. Review errors and serialization separately |
| [Testing](testing.md#pick-a-technique-by-the-risk) | [`proptest`](https://docs.rs/proptest/) for inputs, Tokio time for timers, Loom for interleavings, Stateright for state machines, `cargo-fuzz` for exploration | Separate fuzz target. Model checkers in dev-dependencies |

## Shared state

| Need | Use | Check |
|---|---|---|
| Initialize once | `std::sync::LazyLock` (static), `OnceLock` (fallible or late input) | Initialization that can fail belongs in `main`, not in a lazy static |
| Read-mostly config, routing table, snapshot | [`arc_swap::ArcSwap<T>`](https://docs.rs/arc-swap/) | `load()` once per request and use that guard throughout. `load_full()` to hold across `.await`. Build the new value completely, then `store`. `rcu` retries, so keep its closure pure |
| Many writers to independent keys | [`dashmap`](https://docs.rs/dashmap/) (sharded locks), [`papaya`](https://docs.rs/papaya/) (lock-free reads) | A `dashmap` reference holds a shard lock. Never keep one across `.await` or while touching the same map. Multi-key updates are not atomic |
| Plain counters and flags | `AtomicU64`, `AtomicBool` | `Relaxed` for statistics. A decision from two loads needs a lock or `compare_exchange` |
| Per-thread counters updated in a hot loop | [`crossbeam_utils::CachePadded`](https://docs.rs/crossbeam-utils/), or accumulate locally and merge | False sharing shows as parallel code that slows down with more threads |
| Synchronous channels | `std::sync::mpsc` (one consumer), [`crossbeam-channel`](https://docs.rs/crossbeam-channel/) (many consumers, `select!`) | Bound it. Define the overload reply |
| One writer, everything else | `Mutex<T>` with short critical sections, `RwLock<T>` when readers hold it long | A `Mutex` is the default. `RwLock` costs more per uncontended acquire |

## Bytes and wire formats

| Need | Use | Check |
|---|---|---|
| One integer at an offset | `u32::from_le_bytes(chunk.try_into()?)`, `chunks_exact(N)` | Length before slicing. Name the byte order |
| A fixed-layout record or a slice of them | [`zerocopy`](https://docs.rs/zerocopy/) derives (`FromBytes`, `IntoBytes`, `KnownLayout`, `Immutable`) with `Record::ref_from_bytes`, or [`bytemuck`](https://docs.rs/bytemuck/) (`Pod`, `try_from_bytes`, `try_cast_slice`) | `#[repr(C)]`, no padding, alignment of the source buffer. Use `zerocopy::byteorder` types (`U32<LE>`) for a wire format read on any host |
| Text that may not be UTF-8 | [`bstr`](https://docs.rs/bstr/) (`ByteSlice`, `BStr`) | Lines, trimming and search on `&[u8]`. Convert at display |
| Many needles at once | [`aho-corasick`](https://docs.rs/aho-corasick/) | Build the automaton once. Choose leftmost-first or leftmost-longest |
| Numbers in hot text output | [`itoa`](https://docs.rs/itoa/), [`ryu`](https://docs.rs/ryu/) into one `BufWriter` | `write!` is fine elsewhere |
| A large read-only file | [`memmap2`](https://docs.rs/memmap2/) | Mapping is `unsafe`: another process can truncate or rewrite the file. Use only for files the program controls. A pipe cannot be mapped |
| Compact serde format between our own services | [`postcard`](https://docs.rs/postcard/) | Not self-describing. Version the schema. Bound lengths on untrusted input |
| Schema shared with other languages | [`prost`](https://docs.rs/prost/) (Protocol Buffers), `tonic` for gRPC | Generated code in the build. Unknown fields and defaults |
| Read archived data without decoding | [`rkyv`](https://docs.rs/rkyv/) | Validate untrusted bytes before access. Layout ties readers to the writer's version |

## Tooling

Use what CI already runs. Propose one of these when the gap exists. Installing a tool is the project's decision.

| Gap | Tool | Note |
|---|---|---|
| Slow or flaky test runs | [`cargo-nextest`](https://nexte.st/) | One process per test, retries reported as flaky. Run doctests separately with `cargo test --doc` |
| Advisories, licenses, banned or duplicate crates | [`cargo-deny`](https://embarkstudios.github.io/cargo-deny/) | One `deny.toml`. Run on every lockfile change |
| Accidental breaking change in a published library | [`cargo-semver-checks`](https://docs.rs/crate/cargo-semver-checks/latest) | Before each release. It checks the API surface, not behavior |
| Untested feature combinations | [`cargo-hack`](https://docs.rs/crate/cargo-hack/latest) | `--each-feature` per change, `--feature-powerset` in an extended job |
| Tests that pass with the code broken | [`cargo-mutants`](https://mutants.rs/) | Automates the scratch-copy checks in these guides. Review survivors by hand |
| Coverage | [`cargo-llvm-cov`](https://docs.rs/crate/cargo-llvm-cov/latest) | Shows unexecuted code. Says nothing about assertions |
| Timing checks on shared CI | [`iai-callgrind`](https://docs.rs/iai-callgrind/) (instruction counts), [`divan`](https://docs.rs/divan/) | Counts are stable across noisy runners and blind to cache and I/O. Keep [Criterion](allocation-testing.md#timing-regressions) for wall time on quiet hardware |
| Where time goes | [`samply`](https://github.com/mstange/samply), `perf`, [`tokio-console`](https://docs.rs/tokio-console/) for stuck tasks | [Profile](allocation-testing.md#find-heap-and-cpu-costs) an optimized build with line tables |
| Last few percent on a stable workload | [`cargo-pgo`](https://docs.rs/crate/cargo-pgo/latest) | [Measure tier](performance.md#pick-the-tier). The training run must match production traffic |

## Tasks and cancellation

Reuse the executor. Libraries expose async functions. The caller owns the runtime.

- **[Tokio features](https://docs.rs/tokio/#feature-flags)** — `macros` + `rt-multi-thread` for `#[tokio::main]` ([servers](defaults.md#runtime-and-threads)), `macros` + `rt` for `#[tokio::main(flavor = "current_thread")]` (CLIs and tests). Add `net`, `io-util`, `time`, `sync` as needed. Keep `test-util` in dev-dependencies.
- **Request streams** — [`StreamExt::buffer_unordered(n)`](https://docs.rs/futures/latest/futures/stream/trait.StreamExt.html#method.buffer_unordered) for completion order, `buffered(n)` for input order. [Limit work](../examples/bounded-work.md) before spawning or allocating. Pick positive `n` from pool size, upstream limits and memory per request.
- **Borrowed work** — [`std::thread::scope`](https://doc.rust-lang.org/std/thread/fn.scope.html). Rayon for CPU-heavy collections. Bound concurrency. Keep executor threads free.
- **Fixed set** — `tokio::join!` waits for all. `try_join!` returns on error and drops pending owned futures. Dropping a task handle detaches the task.
- **First completion** — [`tokio::select!`](https://docs.rs/tokio/latest/tokio/macro.select.html). Check cancellation safety of losing branches. A cancelled write can leave a prefix on the wire. Track progress outside the future for retries.
- **First success** — Poll [`futures::stream::FuturesUnordered`](https://docs.rs/futures/latest/futures/stream/struct.FuturesUnordered.html) past errors until success or exhaustion. Define empty and all-failed results. Drop pending owned futures only if cancellation is safe.
- **Spawned tasks** — Check [`JoinSet`](https://docs.rs/tokio/latest/tokio/task/struct.JoinSet.html) results for both `JoinError` and task errors. Signal [`CancellationToken`](https://docs.rs/tokio-util/latest/tokio_util/sync/struct.CancellationToken.html), then drain `join_next()`. Drain even after `abort_all()`. Running [`spawn_blocking`](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html) tasks need their own stop condition.
- **Deadlines** — `tokio::time::timeout` on an owned operation. Code that never yields can overrun. [Test timers](../examples/deadline.md) with `#[tokio::test(start_paused = true)]` and `test-util`.
- **Workers** — Bound the channel. Define overload and shutdown. The [queue example](../examples/shutdown.md) keeps one write in flight, rejects excess input and drains accepted work before returning the first error.

## Other packages

| Need | Use |
|---|---|
| CSV, TOML, URLs, patterns | `csv`, `toml`, `url`, `regex`. Leave quoting and escaping to the format parser |
| Hex, Base64, gzip, Zstandard | `hex`, `base64`, `flate2`, `zstd`. Specify alphabet, padding and framing |
| HTTP and TLS | `reqwest` client, `axum` Tokio server, `tower` middleware. Check deployed TLS backend, roots and [rustls provider](https://docs.rs/rustls/latest/rustls/) |
| SQL | `rusqlite` for synchronous SQLite, `sqlx` for async SQL. Select database and runtime features. Bind parameters |
| Allocator | [`mimalloc`](defaults.md#allocator) in server and batch binaries, `tikv-jemallocator` for heap profiling. Never in a library |
| Cache and single-flight | [`moka`](https://docs.rs/moka/latest/moka/sync/struct.Cache.html) for bounded storage with per-key initialization. Check whether completed results should stay cached |
| CLI tests and performance | `assert_cmd` for processes. [`allocation-counter`, `dhat`, `criterion`](allocation-testing.md) for allocation tests, heap profiles and timings |

## Add a dependency

1. Check `[workspace.dependencies]` and the member manifest. `cargo metadata --format-version 1 --no-deps` lists members, features and targets. Declare direct API use even for transitive crates.
2. `cargo tree -i CRATE` for consumers, `cargo tree -e features -i CRATE` for feature origins, `cargo tree -d` for duplicates. Disambiguate with `CRATE@VERSION`.
3. Read `cargo doc -p CRATE --no-deps` or the resolved version on docs.rs. Check `cargo info CRATE` for features, MSRV and license. Verify target support, native tools, `no_std` and project policy as applicable.
4. Preview with `cargo add -p PACKAGE serde --features derive --dry-run`. Inherit root dependencies with `workspace = true`. Put test helpers in `[dev-dependencies]`. Review manifest and lockfile changes for unrelated upgrades.
5. Check [features](https://doc.rust-lang.org/cargo/reference/features.html) in the consumer. Other dependencies can re-enable defaults. Features select code. They impose no filesystem, network or process restrictions.
