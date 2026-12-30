# Choose storage from the workload

Before implementing a loop, ask which data must survive it, what the common and largest lengths are, and how many owners are alive together. Prefer borrowed inputs, contiguous storage and a result the next consumer can use directly. Check the workspace's [existing dependencies](crates.md) first.

## Sequences and text

| Shape | Start with | Decision that matters |
|---|---|---|
| Read-only input | `&[T]`, `&str`, an iterator or a range into an existing buffer | Borrow until ownership must cross a lifetime boundary. Avoid collecting just to iterate once |
| Exactly N elements | `[T; N]` | Fixed length is part of the type. A large array also enlarges its owner |
| Variable length with a hard upper bound | [`ArrayVec<T, N>`](https://docs.rs/arrayvec/latest/arrayvec/struct.ArrayVec.html) | Use `try_push` and handle capacity errors for external input. Test exactly N and N + 1 |
| Usually short, larger results valid | [`SmallVec`](https://docs.rs/smallvec/) | Inline elements avoid a separate buffer allocation until capacity is exceeded. Keep the spill path correct |
| Large or unpredictable length | `Vec<T>` | Reserve from a bounded estimate. Reuse with `clear()` for repeated work. Decide when to release exceptional capacity |
| Owned sequence with finished length | `Box<[T]>` via `into_boxed_slice()` | Drops spare capacity and can reallocate during conversion. Borrow as a slice. Use `Arc<[T]>` only for shared ownership |
| Usually unchanged text or bytes | `Cow<'a, str>` or `Cow<'a, [u8]>` | Return the borrowed form on the common path. Call `to_mut()` only for an actual edit |
| Many independently owned short strings | [`compact_str::CompactString`](https://docs.rs/compact_str/latest/compact_str/struct.CompactString.html) | Measure UTF-8 byte lengths. Construct directly from borrowed text when possible. Creating a temporary `String` first can already cost an allocation |
| Many repeated names with one shared lifetime | A scoped [string interner](https://docs.rs/string-interner/) and typed symbols | Compare using symbols from the same interner. Bound retention, especially for externally supplied names. Store the original text for durable interchange |

## Choose an inline capacity

1. Count the **output** lengths at the point of allocation. Record the empty fraction, common sizes, tail and number of live values. A parser may read thousands of bytes to produce two IDs.
2. Consider a small set of inline capacities. Check `size_of::<Owner>()` for the enclosing struct or enum, including alignment and padding. Inline space is present even when empty. For example, four inline `String` values reserve room for four string headers. Their text can still allocate.
3. Compare fresh `Vec`, a reused `Vec` when the caller permits it, and the inline candidate. Include empty, common, N, N + 1 and a realistic large case. Count spills and allocations separately. A large reservation can spill early, and clearing a spilled vector can retain its heap buffer.
4. Check memory per owner, move costs and end-to-end time. Inline storage sits inside the owner, which may itself be on the heap. A larger owner can reduce cache density across a million records. Keep capacity out of public contracts unless it expresses a real limit.

The [label example](../examples/inline-storage.md) stores up to four adjacent runs inline and checks the first spill. The [ranking example](../examples/scores.md) returns at most three winners, but its temporary rows hold **every distinct name** before selection. Using an inline capacity of three for those rows would target the wrong length.

## Bytes, buffers and search

- For zero-copy parsing, keep one input buffer alive and return subslices or offsets. Validate text boundaries before slicing. If retaining a tiny field would keep a large request alive, copy that field deliberately.
- Start with `Vec<u8>` for a single owner. Use [`BytesMut`](https://docs.rs/bytes/latest/bytes/struct.BytesMut.html) for a growable receive buffer. Split a complete frame with `split_to(n)` after checking its length, then `freeze()` it to share immutable `Bytes`. Include outstanding frames in the memory budget.
- For a single delimiter try [`memchr::memchr`](https://docs.rs/memchr/). For a byte substring use `memchr::memmem::find`. Reuse [`memmem::Finder`](https://docs.rs/memchr/latest/memchr/memmem/struct.Finder.html) when the needle is constant across many inputs. Keep format-aware parsing for quoting, escaping and validation.

## IDs, maps and lifetimes

| Workload | Candidate | Guardrail |
|---|---|---|
| Dense IDs or append-only graph | `Vec<Node>` indexed by a typed `NodeId` | Keep indexing inside the owner. Validate external IDs. Removing or reordering entries can invalidate indices |
| Delete and reuse slots while old handles survive | [`slotmap`](https://docs.rs/slotmap/) | Use separate key types for distinct domains. Test that a removed key cannot access its replacement |
| Dense flags or membership | A word mask for a small fixed set, [`bitvec`](https://docs.rs/bitvec/) for a larger packed set | Specify bit order for external formats. Weigh space savings against individual updates and contention |
| Many short-lived values discarded together | A phase-scoped [`bumpalo::Bump`](https://docs.rs/bumpalo/) | Keep references inside that phase. Ordinary arena allocations skip destructors on reset. Keep resources needing cleanup under explicit ownership |
| Sparse or externally supplied keys | Standard randomized `HashMap` or `HashSet` | Use `BTreeMap` for sorted traversal and `IndexMap` for insertion order. Preserve order and removal semantics |
| Hashing dominates a profile on trusted internal IDs | Compare [`rustc_hash::FxHashMap`](https://docs.rs/rustc-hash/) with the current map and a dense vector | Keep randomized hashing for attacker-controlled keys. Benchmark representative hits, misses and insertions before switching |

## Parallel work and synchronization

Start with a sequential pass. For independent CPU-heavy batches compare [Rayon](https://docs.rs/rayon/) over chunks with per-worker accumulation and a final merge. Keep ordering and floating-point reduction requirements explicit. Bound concurrency across the whole process, including any async runtime.

Reduce sharing and shorten critical sections first. For a measured synchronous lock bottleneck, compare [`parking_lot::Mutex`](https://docs.rs/parking_lot/latest/parking_lot/type.Mutex.html) with `std::sync::Mutex` under both light and realistic contention. Review panic recovery because `parking_lot` does not poison the lock. Keep blocking guards out of await points. Require a profile, a correctness argument and concurrency tests before introducing custom pools or lock-free structures.
