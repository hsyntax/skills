# Rust mistakes that survive a clean build

Reproduce the symptom with the smallest input, schedule or build that exposes it. Keep the regression. Several rows below have a Clippy lint. Turn them on [once for the workspace](defaults.md#lints).

## Ownership fixes that move the cost

| Symptom | Cause | Fix and check |
|---|---|---|
| One clone per lookup | An owned key just to probe a map | Borrow until insertion. For frequent hits on `HashMap<String, V>`, try `get_mut` with `&str` first. Measure hits, the extra probe on misses and the real mix |
| Cache hits call `build()` | `unwrap_or(build())` and `or_insert(build())` evaluate eagerly | Use `unwrap_or_else(build)` or `or_insert_with(build)`. Build inside the closure. Count calls on hits and misses |
| Every decoded record allocates its strings | Owned `String` fields, or `Cow` inside a `Vec` | [Borrow from the input](defaults.md#decode-without-copying) with `#[serde(borrow)]` and a newtype for elements. Assert `Cow::Borrowed` in a test |
| Decoding fails only on some inputs | `&'a str` field meets an escaped string | `Cow<'a, str>`. Test one escaped value |
| Small queued messages hold a large heap | A slice or shared `Bytes` view pins the receive buffer | Copy the small part that outlives the batch. Measure live bytes with a full queue |
| One large batch raises memory use indefinitely | `clear()` keeps capacity | Reuse normal buffers. Cap retained capacity between batches. Replay one large input then many small ones |
| Inline storage slows a scan | Larger records, padding or costly moves | Multiply record size by live count. Compare [layout, allocations](allocation-testing.md), spills and scan time with `Vec` |
| A generic helper bloats the binary | A large body instantiated per reader, closure or conversion | Convert in a thin generic function. Share a concrete implementation. Compare optimized size, build time and throughput |

## Accidental quadratic work

| Symptom | Cause | Fix |
|---|---|---|
| Slow queue drain | `Vec::remove(0)` shifts the tail | Consume with `into_iter`, advance a slice or use `VecDeque::pop_front` for interleaved pushes and pops. `swap_remove` changes order |
| Joins slow down as both inputs grow | `find` or `contains` scans per row | Index once or merge sorted inputs. Preserve duplicates and first-match rules. Collecting into a map can keep the last value |
| Slow text traversal | `s.chars().nth(i)` restarts decoding | Walk `char_indices` once. Keep byte offsets. Bytes, Unicode scalars and graphemes have different boundaries |
| Slow output assembly | `format!` copies the entire prefix each time | Append with `push_str`, use `write!` on one buffer or stream to a buffered writer |

Compare several sizes, duplicate-heavy inputs and the worst order. Check results against a small independent implementation. Time them separately.

## Silent changes to results

| Symptom | Cause | Fix |
|---|---|---|
| Partial input looks complete | `filter_map(Result::ok)` drops read errors | Propagate with `?`. Count and report permitted skips separately |
| Missing tail | `zip` stops at the shorter input | Check slice lengths or match both iterators at EOF |
| Wrong range on another target or in release | `n as usize` narrows or changes sign, `start + n` overflows | Use `try_from`, `checked_add` and `get`. Test zero, the limit and one past it at the target width |
| Missing IDs in release | `debug_assert!(seen.insert(id))` skips insertion with debug assertions off | Insert first. Assert on the result. Run a release regression |
| Tied winners vary | Unordered input decides the tie | Specify a total tie break and [test permutations](../examples/property-testing.md) |
| A persistent stream hangs or exhausts memory | `read_to_end` waits for EOF | Frame records. Bound lengths before allocation. Distinguish clean EOF from [truncation](../examples/streaming.md) |

## Async and shared state

- **Readers queue behind a reload** — A lock is held while the new table is built, or taken per lookup. Build off to the side and [swap a snapshot](crates.md#shared-state). Load once per request.
- **Handler stalls** — A guard spans `.await`. Copy the data or move out a batch, end the critical section, then do I/O. Recheck a version or use a transaction if another writer can invalidate the decision. An async mutex still serializes access.
- **Memory grows despite a semaphore** — Tasks waiting for permits already hold inputs. Acquire before spawning or [poll a bounded set of futures](../examples/bounded-work.md). Bound queued bytes and completed results behind a slow request.
- **One timeout, two writes** — The remote write can commit before cancellation. Dropping a Tokio task handle detaches it. Define who cancels and how callers detect partial progress or commit. Drop the reply after commit and retry with the same key.
- **Parallel code runs slower** — Look for locks and `Arc::clone` per item, tiny jobs, blocking calls on executor threads, pools per request, adjacent counters written by different threads and a contended system allocator ([allocator default](defaults.md#allocator)). Share once per worker, batch locally and merge. Check reduction order, especially for floats.

## Diagnose the cause before broadening the API

- **Spawn requires `'static`** — `async move` moves references too. Await borrowed work directly or move an owner into the task. Avoid leaks and unrelated `'static` bounds.
- **Future isn't `Send`** — Read the note about values live across suspension. Check captures and return types. End the guard's scope or keep thread-affine state local. Never add an unsafe marker impl to satisfy an executor.
- **Trait impl exists but the bound fails** — Compare qualified types, references and wrappers. Check for distinct trait versions with `cargo tree -d` and `cargo tree -i CRATE@VERSION`. Align consumers or adapt at the boundary.
- **Documented method missing** — Check the trait import, resolved version, target and features. Reproduce with the [failing member alone](cargo.md#debug-a-feature-mismatch) before changing workspace defaults.
