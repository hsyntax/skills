# Choosing a crate

Start with the workspace's existing choice. The names below are defaults for a missing capability. Add only what the task needs.

1. Inspect `cargo metadata --format-version 1 --no-deps` for members, features and targets. Check `[workspace.dependencies]` and the member's own manifest. A transitive dependency still needs a direct declaration to use its API.
2. Use `cargo tree -i CRATE` to find consumers, `cargo tree -e features -i CRATE` for feature origins, and `cargo tree -d` to diagnose duplicate versions. Qualify ambiguous names with `CRATE@VERSION`.
3. Look up the resolved version with `cargo doc -p CRATE --no-deps` or the matching version on docs.rs. For a new dependency check `cargo info CRATE` for features, MSRV and license. Check support for the target, native build tools, `no_std` and the project's dependency policy as applicable.
4. Preview with `cargo add -p PACKAGE serde --features derive --dry-run`. Use `workspace = true` where the root already declares the dependency. Put test helpers under `[dev-dependencies]`. Inspect the manifest and lockfile diff for unrelated upgrades.
5. Verify the resulting [features](https://doc.rust-lang.org/cargo/reference/features.html) in the actual consumer. Another dependency can re-enable defaults. Cargo features select code and do not restrict filesystem, network or process access.

## Common Rust APIs

| Need | Choose | Watch for |
|---|---|---|
| Typed errors | An enum and [`thiserror`](https://docs.rs/thiserror/) for `Error`, `Display` and conversions | Use `#[from]` for an unambiguous source. For two operations with the same source type, use `map_err` with distinct variants and `#[source]` |
| Application diagnostics | [`anyhow::Context`](https://docs.rs/anyhow/) for context at a CLI or job boundary | Keep errors typed where a caller must recover. Attach paths and operation names without logging secrets |
| Dependency injection and tests | A value for fixed time, `FnMut` for one operation, `Read` / `Write` for streams, a small trait for a protocol | Pass `&[u8]` and `Vec<u8>` to tests. Use `Cursor` if seeking. Use [`tempfile`](https://docs.rs/tempfile/) for real filesystem behavior and [`cap-std`](https://docs.rs/cap-std/) for directory-relative authority |
| Rollback on failure | A resource's own guard or [`scopeguard`](https://docs.rs/scopeguard/) for a local rollback action | Arm the guard before the first fallible operation and disarm after success. A panic-only guard misses ordinary `Err` returns |
| Inline storage | [`smallvec`, `arrayvec` and `compact_str`](data-structures.md#sequences-and-text) | Check the common and worst cases. Inline elements increase the size of every owner |
| Arenas, handles and packed flags | [`bumpalo`, `slotmap` and `bitvec`](data-structures.md#ids-maps-and-lifetimes) | Check destruction, index validity and representation requirements |
| Insertion-ordered maps and sets | [`indexmap::IndexMap`](https://docs.rs/indexmap/latest/indexmap/map/struct.IndexMap.html) or `IndexSet` | Choose `shift_remove` to retain order or `swap_remove` when moving the last entry is acceptable. Sorted keys use `BTreeMap` |
| Byte buffers and search | [`bytes` and `memchr`](data-structures.md#bytes-buffers-and-search) | Check how long the backing buffer stays alive and reuse repeated search setup |
| Profile-guided substitutions | [`rustc-hash`](data-structures.md#ids-maps-and-lifetimes) for trusted keys, [`parking_lot`](data-structures.md#parallel-work-and-synchronization) for synchronous locks | Check collision exposure and panic recovery. Compare with the standard implementation under the actual workload |
| JSON derives | [`serde` with `derive`](https://serde.rs/derive.html) and [`serde_json`](https://docs.rs/serde_json/) | Use `from_slice` and `to_writer` for typed data. Use `#[serde(try_from = "…")]` or convert a wire struct to validate invariants. [Worked example](../examples/scores.md) |
| CLI derives | [`clap` with `derive`](https://docs.rs/clap/latest/clap/_derive/_tutorial/index.html), `Parser`, `Subcommand` | Parse paths as `PathBuf`. Test `try_parse_from` with the program name at index zero and include invalid arguments |
| Dates and timestamps | [`time`](https://docs.rs/time/) for calendar types and RFC 3339 with `parsing` or `formatting` as needed | An offset alone cannot encode a region's daylight saving rules. Use the project's zone database for civil scheduling |
| Logs and secrets | [`tracing`](https://docs.rs/tracing/) for events and spans, `tracing-subscriber` at the application root, [`secrecy`](https://docs.rs/secrecy/) for sensitive values | Select fields explicitly. Skip sensitive arguments in instrumentation. Review error messages and serialization separately |
| Testing and verification | [`proptest`](https://docs.rs/proptest/) for generated inputs, Tokio test time for timers, Loom for thread interleavings, Stateright for state machines, `cargo-fuzz` for input exploration | Choose by [risk](testing.md#pick-a-technique-by-the-risk). Keep the fuzz target separate and model checkers in dev-dependencies |

## Tasks and cancellation

Use the existing executor. For a new async application start with [Tokio's feature list](https://docs.rs/tokio/#feature-flags). Enable `rt` and `macros` for `#[tokio::main(flavor = "current_thread")]` or `rt-multi-thread` and `macros` for the default multi-threaded `#[tokio::main]`. Add `net`, `io-util`, `time` and `sync` as needed. Keep `test-util` in dev-dependencies. Libraries should expose async functions and let the caller own the runtime.

For a large request stream, use [`StreamExt::buffer_unordered(n)`](https://docs.rs/futures/latest/futures/stream/trait.StreamExt.html#method.buffer_unordered) on a stream of request futures when completion order is acceptable. Use `buffered(n)` when results must follow input order. Choose a positive limit from the connection pool, upstream limits and memory per request. Apply it before spawning or allocating work for the entire input.

- **Borrowed parallel work** fits [`std::thread::scope`](https://doc.rust-lang.org/std/thread/fn.scope.html). For CPU-heavy collection operations use `rayon` parallel iterators. Bound concurrency and avoid blocking executor threads.
- **A fixed set of futures** can use `tokio::join!` to wait for every result. `try_join!` returns on error and drops remaining owned futures. If those futures are spawned task handles, dropping them detaches the tasks.
- **First completion** with [`tokio::select!`](https://docs.rs/tokio/latest/tokio/macro.select.html) requires checking each losing operation's cancellation safety. Dropping a partially completed write can leave a prefix on the wire. Keep progress outside the dropped future when retrying.
- **First success** across many futures can use [`futures::stream::FuturesUnordered`](https://docs.rs/futures/latest/futures/stream/struct.FuturesUnordered.html). Continue past individual errors until success or exhaustion. Decide what to report for empty input and for all failures. Dropping the remaining owned futures is appropriate only if cancellation is safe.
- **Spawned tasks** need an owner. With [`JoinSet`](https://docs.rs/tokio/latest/tokio/task/struct.JoinSet.html), inspect both `JoinError` and the task's own result. For graceful shutdown, signal [`CancellationToken`](https://docs.rs/tokio-util/latest/tokio_util/sync/struct.CancellationToken.html) and drain `join_next()`. If aborting is acceptable, `abort_all()` still needs a drain to observe completion. Already running [`spawn_blocking`](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html) work needs its own stop condition.
- **Deadlines** can wrap an owned operation in `tokio::time::timeout`. It cannot preempt code that never yields. Use `#[tokio::test(start_paused = true)]` and the `test-util` feature for [deterministic timer tests](../examples/deadline.md).

For a long-lived worker, use a bounded channel and decide what happens to submissions at capacity and during shutdown. The [queue and shutdown example](../examples/shutdown.md) keeps one write in flight, rejects excess input and finishes accepted work before returning the first error.

## Other packages

| Task | Starting point |
|---|---|
| CSV, TOML, URLs, regular expressions | `csv`, `toml`, `url`, `regex`. Use a format parser for quoting and escaping |
| Hex, Base64, gzip, Zstandard | `hex`, `base64`, `flate2`, `zstd`. Specify the alphabet, padding or framing required by the protocol |
| HTTP and TLS | `reqwest` for clients, `axum` for Tokio servers, `tower` for middleware. Check the selected TLS backend, roots and [rustls provider](https://docs.rs/rustls/latest/rustls/) against deployment requirements |
| SQL | `rusqlite` for synchronous SQLite, `sqlx` for async SQL. Select the actual database and runtime features and bind query parameters |
| Cache and single-flight | [`moka`](https://docs.rs/moka/latest/moka/sync/struct.Cache.html) for a bounded cache with per-key initialization. Decide whether completed results should stay cached before using it for duplicate requests |
| CLI integration and performance | `assert_cmd` for process behavior, [`allocation-counter`, `dhat` and `criterion`](allocation-testing.md) for allocation checks, heap profiles and timing. Isolate allocator instrumentation from timing runs |
