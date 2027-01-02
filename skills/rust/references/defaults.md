# Fast defaults for new code

Apply these when creating a crate, binary or service. No benchmark is needed first. In an existing project keep what is there and change one for a stated reason. The [worked example](../examples/fast-defaults.md) compiles all of them together.

| Choice | Default for new code | Skip or change when |
|---|---|---|
| [Release profile](#release-profile) | `lto = "thin"`, `codegen-units = 1`, `debug = "line-tables-only"` | Release builds are the inner loop. Use a second profile for shipping |
| [Allocator](#allocator) | `mimalloc` as `#[global_allocator]` in a multi-threaded server or batch binary | A library, a short single-threaded CLI, a target without a C toolchain |
| [Hasher](#hasher) | `FxHashMap` for keys the program generates. Randomized `HashMap` for keys a client can choose | Sorted output → `BTreeMap`. Dense IDs → `Vec` |
| [Decoding](#decode-without-copying) | `#[serde(borrow)]` with `Cow<'a, str>` when the value dies before the input | The value is stored past the input. Own it once at that point |
| [Runtime](#runtime-and-threads) | Multi-thread Tokio for a server, `current_thread` for a CLI or test | A library. The caller owns the runtime |
| [Lints](#lints) | A `[workspace.lints]` table that fails CI | Never. Allow single findings locally with a reason |

Expect uneven returns. On three [measured workloads](#what-the-defaults-bought), the hasher and the allocator each moved a hash-bound or allocation-bound job by 1.3× to 1.9×. The profile moved them by 5% or less. Apply all of them, and look at the hasher, allocator and copies first when something is slow.

The [measure tier](performance.md#pick-the-tier) still applies to `unsafe`, SIMD, lock-free structures, custom pools, forced inlining, `target-cpu=native` and PGO.

## Release profile

Put profiles in the workspace root. Members' profile tables are ignored.

```toml
[profile.release]
lto = "thin"
codegen-units = 1
debug = "line-tables-only"
```

- **`lto` and `codegen-units`** — Inlining across crates and one optimization unit per crate. Release builds take longer. Debug builds and `cargo test` keep their speed.
- **`debug = "line-tables-only"`** — File and line in backtraces and profiles at a modest size cost. For a small artifact add `split-debuginfo = "packed"` or `strip = "debuginfo"` and keep the symbols elsewhere.
- **`panic = "abort"`** — Smaller and slightly faster, but no unwinding: `catch_unwind` stops working, one panicking task ends the process and destructors are skipped. Offer it for a binary whose supervisor restarts it. Never set it for a library's users.
- **`opt-level`** — Leave at 3. Try `"s"` only for a size target.
- **Slow dev builds of heavy dependencies** — `[profile.dev.package."*"] opt-level = 1` speeds tests that spend their time inside dependencies.

## Allocator

A server or parallel batch job allocates from many threads. The system allocator on musl and some glibc configurations contends there. Name the allocator once, in the binary.

- **Where** — `#[global_allocator] static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;` in `main.rs`. Never in a library: the final binary chooses.
- **Which** — [`mimalloc`](https://docs.rs/mimalloc/) builds with a C compiler and needs no configuration. [`tikv-jemallocator`](https://docs.rs/tikv-jemallocator/) adds heap profiling and tuning, with no MSVC support. Keep the system allocator for a short single-threaded tool.
- **Check** — Resident memory can rise while throughput improves. Report both. [Allocation counters and DHAT](allocation-testing.md) install their own global allocator, so keep them in separate test binaries.

## Hasher

`std`'s `HashMap` is randomized against collision attacks and slower on short keys. Decide by who chooses the keys.

| Keys | Use |
|---|---|
| Integers or IDs the program assigns | [`rustc_hash::FxHashMap`](https://docs.rs/rustc-hash/) |
| Internal strings, or mixed keys where Fx distributes poorly | [`foldhash`](https://docs.rs/foldhash/) with `HashMap<K, V, foldhash::fast::RandomState>` |
| Anything a client, file or peer can choose **and insert** | `std::collections::HashMap` |
| Dense small integers | `Vec<T>` indexed by a typed ID. No hashing |

Probing a fixed table with hostile keys cannot build collision chains. Inserting them can. Keep the map type in one alias so the choice is one line.

## Decode without copying

Deserialize into a struct that borrows from the input buffer. Read the input once, decode, finish the work, then drop the buffer.

| Field | Behavior |
|---|---|
| `#[serde(borrow)] name: Cow<'a, str>` | Borrows plain text. Allocates only when the JSON string has escapes |
| `name: &'a str` | **Fails** on any escaped string. Use only for formats without escapes |
| `#[serde(borrow)] tags: Vec<Cow<'a, str>>` | Compiles, but every element allocates |
| `tags: Vec<Text<'a>>` with `#[serde(transparent)] struct Text<'a>(#[serde(borrow)] Cow<'a, str>);` | Elements borrow. Same for `Option` and map values |
| `#[serde(borrow)] raw: &'a RawValue` (`serde_json` feature `raw_value`) | A subtree left unparsed |

- `serde_json::from_slice` and `from_str` can borrow. `from_reader` cannot: read into a buffer first or use `Deserializer::from_reader(...).into_iter()` with owned records.
- A borrowed record pins the whole buffer. Copy the small part that [outlives the batch](traps.md#ownership-fixes-that-move-the-cost).
- A derived struct also decodes from an array of its fields in order, and a newtype from a one-element array unless it is `transparent`. Reject what the format does not allow and test it.
- Test one escaped and one plain value and assert which variant came back.

## Runtime and threads

- **Server** — `#[tokio::main]` with `rt-multi-thread`. Handlers stay `Send`. CPU-heavy or blocking work goes to `spawn_blocking` or a Rayon pool, with a bound.
- **CLI, test or one connection** — `#[tokio::main(flavor = "current_thread")]`. No synchronization cost and `!Send` futures work.
- **Batch CPU** — `std::thread::scope` for a few borrowed chunks, Rayon for collections. Split input at record boundaries, accumulate per thread, merge once. Keep results independent of the thread count, including which error is reported.
- **Shared read-mostly state** — [`arc-swap`](crates.md#shared-state). One `load()` per request. Writers build the next value off to the side and `store` it.

## What the defaults bought

Medians from this skill's own evaluation tasks on one 8-core Linux host, release builds, four worker threads. Treat them as the order of magnitude, not a promise.

| Workload | Change from the default | Slower by |
|---|---|---|
| Decode 32 MiB of 16-byte records into per-sensor stats | `std` hasher instead of `FxHashMap` on `u32` keys | 1.4× to 1.9× |
| Total 600,000 JSON lines per user on 4 threads | System allocator (glibc) instead of `mimalloc` | 1.3× to 1.5× |
| Same | Owned `String` fields instead of borrowed | 1.0× to 1.1× |
| Route lookups against a published table on 4 threads | A lock per lookup instead of one snapshot per batch | 1.3× to 2.0× |
| Same | `std` hasher on string keys | 1.1× |
| All three | Cargo's default release profile instead of thin LTO and one codegen unit | 1.0× to 1.05× |

## Lints

Put the table in the workspace root and add `[lints] workspace = true` to every member. CI already runs Clippy with `-D warnings`, so each `warn` below fails the build.

```toml
[workspace.lints.rust]
unsafe_code = "forbid"

[workspace.lints.clippy]
or_fun_call = "warn"
debug_assert_with_mut_call = "warn"
cast_possible_truncation = "warn"
cast_possible_wrap = "warn"
cast_sign_loss = "warn"
format_push_string = "warn"
redundant_clone = "warn"
needless_collect = "warn"
large_futures = "warn"
```

| Lint | [Trap](traps.md) it catches |
|---|---|
| `or_fun_call` | `unwrap_or(build())` and `or_insert(build())` run on every hit |
| `debug_assert_with_mut_call` | `debug_assert!(seen.insert(id))` vanishes in release |
| `cast_possible_truncation`, `cast_possible_wrap`, `cast_sign_loss` | `n as usize` changes the value on another target |
| `format_push_string` | `s += &format!(…)` copies per append |
| `redundant_clone`, `needless_collect` | A clone or a collection nobody needed |
| `large_futures` | A big future moved on every poll. Box it |

On by default and worth keeping on: `await_holding_lock`, `lines_filter_map_ok`, `let_underscore_lock`.

- **`unsafe_code`** — `forbid` where there is no FFI. With FFI use `deny` and `#[expect(unsafe_code, reason = "…")]` on the one owning module.
- **Libraries** — Add `missing_errors_doc`, `missing_panics_doc` and `unwrap_used`. Set `allow-unwrap-in-tests = true` in `clippy.toml`.
- **Exceptions** — `#[expect(clippy::NAME, reason = "…")]` on the item. `expect` warns once the finding disappears, so stale exceptions surface.
- **Whole groups** — Avoid `pedantic = "warn"` as a blanket. New toolchains add lints and break CI. Pick names.
