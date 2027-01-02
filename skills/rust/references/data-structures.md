# Choose storage from the workload

Borrow the input. Size storage for what survives the loop. Check common and maximum lengths, live owners and [workspace dependencies](crates.md#add-a-dependency).

## Sequences and text

| Need | Use | Check |
|---|---|---|
| One pass | `&[T]`, `&str`, an iterator or a range into the input | Borrow while the owner lives. Skip the intermediate collection |
| Exactly N elements | `[T; N]` | Length is part of the type. Large arrays enlarge the owner |
| At most N | [`ArrayVec<T, N>`](https://docs.rs/arrayvec/latest/arrayvec/struct.ArrayVec.html) | `try_push` for external input. Handle overflow. Test N and N + 1 |
| Usually short, longer valid | [`SmallVec<[T; N]>`](https://docs.rs/smallvec/) | Keep the common case inline. Test the first heap spill |
| Large or unpredictable | `Vec<T>` | [Size the output](#size-the-output). Reuse with `clear()`. Decide when to release exceptional capacity |
| Finished length | `vec.into_boxed_slice()` → `Box<[T]>` | Drops spare capacity, may reallocate. Borrow as a slice. `Arc<[T]>` for shared ownership |
| Usually unchanged | `Cow<'a, str>`, `Cow<'a, [u8]>` | Return the borrow. Call `to_mut()` on the first edit |
| Many short owned strings | [`compact_str::CompactString`](https://docs.rs/compact_str/latest/compact_str/struct.CompactString.html) | Measure UTF-8 bytes. Construct from borrowed text. A temporary `String` may already allocate |
| Repeated names, one lifetime | Scoped [string interner](https://docs.rs/string-interner/) and typed symbols | Compare symbols from the same interner. Bound retention of external names. Persist the text |

## Size the output

One ID per enabled row? Reserving `rows.len()` wastes space when few qualify. For a cheap, repeatable filter over a slice, try two passes.

1. Select with `let enabled = rows.iter().filter(|row| row.enabled);`
2. Count with `let mut ids = Vec::with_capacity(enabled.clone().count());`
3. Fill with `ids.extend(enabled.map(|row| row.id));`

Compare the extra scan with one pass and geometric growth from `Vec::new()`. Keep a single pass for streams or predicates with side effects. Check equal results, elapsed time and [peak live bytes](allocation-testing.md#enforce-a-hot-path-budget) on sparse and dense inputs.

Allocator cost still dominates after sizing and reuse? On Rust 1.100+, accept an existing [`Allocator`](https://doc.rust-lang.org/std/alloc/trait.Allocator.html) and use [`Vec::with_capacity_in(n, alloc)`](../examples/stdlib.md#choose-an-allocator-for-one-buffer) for that buffer. The result is `Vec<T, A>`. Keep the choice internal unless callers need the allocator in the API. Check support per collection. On older Rust, reuse a caller-owned buffer. Compare with `Vec::with_capacity(n)` on the same optimized workload. Keep the process allocator unchanged.

## Choose an inline capacity

The [labels example](../examples/inline-storage.md) keeps four runs inline and tests five. The [ranking example](../examples/scores.md) returns three winners. Its scratch buffer holds **every distinct name**.

1. Measure lengths **where the buffer grows**. Count empty, common and long results and concurrent owners.
2. Try a few values of N. Check [`size_of::<Owner>()`](allocation-testing.md#layout-regressions) including padding. Even an empty `SmallVec<[String; 4]>` has room for four headers. The text can still allocate.
3. Compare a fresh `Vec`, a reused `Vec` if possible and inline storage at zero, typical length, N, N + 1 and a realistic large size. [Count allocations](allocation-testing.md#enforce-a-hot-path-budget) and spills separately. Reserving can spill early. `clear()` can retain a spilled buffer.
4. Compare move cost, memory per owner and end-to-end time. Inline storage lives inside its owner, even on the heap. Larger records fit fewer to a cache line. Expose N in the API only for a real limit.

## Bytes, buffers and search

- **Parsing** — Return subslices or offsets into one live buffer. Check UTF-8 boundaries. Copy a small field if it would keep a large request alive.
- **Records** — Read a fixed layout with `from_le_bytes` per field or a [`zerocopy` / `bytemuck`](crates.md#bytes-and-wire-formats) view of the whole record. Neither needs `unsafe`. Decode [serde input by borrowing](defaults.md#decode-without-copying).
- **First separator** — [`line.split_once(|&b| b == b'=')`](https://doc.rust-lang.org/std/primitive.slice.html#method.split_once) on `&[u8]` (1.101+) returns [two borrowed slices](../examples/stdlib.md#split-at-the-first-byte) or `None`. On older Rust use `splitn(2, …)` and check the second item.
- **Frames** — `Vec<u8>` for one owner. To share immutable `Bytes`, check the frame length against the available bytes, then call `buf.split_to(n).freeze()` on [`BytesMut`](https://docs.rs/bytes/latest/bytes/struct.BytesMut.html). Budget for outstanding frames.
- **Search** — [`memchr::memchr`](https://docs.rs/memchr/) for one byte, `memchr::memmem::find` for a substring, [`memmem::Finder`](https://docs.rs/memchr/latest/memchr/memmem/struct.Finder.html) for a repeated needle. Use the format parser for quoting, escaping and validation.

## IDs, maps and lifetimes

| Need | Use | Check |
|---|---|---|
| Dense IDs, append-only graph | `Vec<Node>` indexed by a typed `NodeId` | Validate external IDs inside the owner. Removal and reordering can invalidate indices |
| Reuse slots with old handles still live | [`slotmap`](https://docs.rs/slotmap/) | Separate key types by domain. Test that a removed key can't reach its replacement |
| Dense flags | Word mask for a small fixed set, [`bitvec`](https://docs.rs/bitvec/) for larger sets | Specify wire bit order. Measure update costs and contention |
| Free a whole phase at once | [`bumpalo::Bump`](https://docs.rs/bumpalo/) | Keep borrows inside the phase. Reset skips ordinary arena values' destructors. Own resources needing cleanup separately |
| Keys a client, file or peer can insert | Randomized `HashMap` / `HashSet` | Sorted keys → `BTreeMap`. Insertion order → [`IndexMap`](crates.md#common-rust-apis). Check removals |
| Keys the program assigns | [`rustc_hash::FxHashMap`](defaults.md#hasher) in new code, `foldhash` for strings | Dense IDs → a vector, no hashing. In an existing project keep its map unless hashing shows in a profile |

## Parallel work and synchronization

- **CPU** — Compare a sequential pass with [Rayon](https://docs.rs/rayon/) over independent chunks. Accumulate locally, then merge. Preserve order and floating-point reduction rules. Bound workers across the process, including the async runtime.
- **Read-mostly state** — Publish an immutable snapshot with [`ArcSwap`](crates.md#shared-state). Readers `load()` once per request and never block a writer. Build the replacement completely before `store`, so a failed reload leaves the old one serving.
- **Exclusive field** — Share a record whose [receiver](../examples/stdlib.md#share-metadata-while-keeping-the-receiver-exclusive) is only used through `&mut`? Wrap that field in [`std::sync::SyncView`](https://doc.rust-lang.org/std/sync/struct.SyncView.html) (1.101+). It keeps a non-`Sync` value inaccessible through shared references. It adds neither locking nor `Send`. On older Rust, keep the receiver outside the shared record. If shared callers must receive, use a lock or give one task ownership.
- **Locks** — `std::sync::Mutex` by default. Reduce sharing and shorten critical sections. Drop blocking guards before `.await`. If lock cost dominates, compare [`parking_lot::Mutex`](https://docs.rs/parking_lot/latest/parking_lot/type.Mutex.html) and `std::sync::Mutex` under light and typical contention. Review panic recovery (`parking_lot` skips poisoning).
- **Custom pools or lock-free structures** — Require a profile, a correctness argument and [concurrency tests](simulation.md).
