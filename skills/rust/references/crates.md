# Choosing a crate

Reuse workspace choices. [Add a dependency](#add-a-dependency) only for a missing capability.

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
| Measured bottlenecks | [`rustc-hash`](data-structures.md#ids-maps-and-lifetimes) for trusted keys, [`parking_lot`](data-structures.md#parallel-work-and-synchronization) for synchronous locks | Compare with `std`. Check collision exposure and panic recovery |
| JSON | [`serde` + `derive`](https://serde.rs/derive.html), [`serde_json`](https://docs.rs/serde_json/) | `from_slice`, `to_writer`. Validate with `#[serde(try_from = "…")]` or convert a wire struct. [Parse scores](../examples/scores.md) |
| CLI | [`clap` + `derive`](https://docs.rs/clap/latest/clap/_derive/_tutorial/index.html), `Parser`, `Subcommand` | `PathBuf` for paths. Test `try_parse_from` with program name at index zero. Include invalid arguments |
| Dates, RFC 3339 | [`time`](https://docs.rs/time/) + `parsing` or `formatting` | Offsets lack daylight saving rules. Use the project's zone database for civil scheduling |
| Logs and secrets | [`tracing`](https://docs.rs/tracing/) events and spans, `tracing-subscriber` at startup, [`secrecy`](https://docs.rs/secrecy/) | Select fields explicitly. Skip sensitive arguments. Review errors and serialization separately |
| [Testing](testing.md#pick-a-technique-by-the-risk) | [`proptest`](https://docs.rs/proptest/) for inputs, Tokio time for timers, Loom for interleavings, Stateright for state machines, `cargo-fuzz` for exploration | Separate fuzz target. Model checkers in dev-dependencies |

## Tasks and cancellation

Reuse the executor. Libraries expose async functions. The caller owns the runtime.

- **[Tokio features](https://docs.rs/tokio/#feature-flags)** — `macros` + `rt` for `#[tokio::main(flavor = "current_thread")]`, `macros` + `rt-multi-thread` for `#[tokio::main]`. Add `net`, `io-util`, `time`, `sync` as needed. Keep `test-util` in dev-dependencies.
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
| Cache and single-flight | [`moka`](https://docs.rs/moka/latest/moka/sync/struct.Cache.html) for bounded storage with per-key initialization. Check whether completed results should stay cached |
| CLI tests and performance | `assert_cmd` for processes. [`allocation-counter`, `dhat`, `criterion`](allocation-testing.md) for allocation tests, heap profiles and timings |

## Add a dependency

1. Check `[workspace.dependencies]` and the member manifest. `cargo metadata --format-version 1 --no-deps` lists members, features and targets. Declare direct API use even for transitive crates.
2. `cargo tree -i CRATE` for consumers, `cargo tree -e features -i CRATE` for feature origins, `cargo tree -d` for duplicates. Disambiguate with `CRATE@VERSION`.
3. Read `cargo doc -p CRATE --no-deps` or the resolved version on docs.rs. Check `cargo info CRATE` for features, MSRV and license. Verify target support, native tools, `no_std` and project policy as applicable.
4. Preview with `cargo add -p PACKAGE serde --features derive --dry-run`. Inherit root dependencies with `workspace = true`. Put test helpers in `[dev-dependencies]`. Review manifest and lockfile changes for unrelated upgrades.
5. Check [features](https://doc.rust-lang.org/cargo/reference/features.html) in the consumer. Other dependencies can re-enable defaults. Features select code. They impose no filesystem, network or process restrictions.
