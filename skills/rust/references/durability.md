# Recover from interrupted writes

A successful `write_all` can leave data in a buffer. After rename, readers can see a snapshot that might still disappear on power loss. Specify what commits together, when to acknowledge it and which failures the storage engine or file format must survive.

## Replace one file

For a snapshot in an application-controlled directory on a local Linux filesystem with atomic replacement and directory sync, use this order.

1. **Serialize writers** for read-modify-write. Concurrent renames can lose earlier updates.
2. **Create exclusively** in the destination directory (`tempfile::NamedTempFile::new_in`). Set permissions and metadata on the new file. Replacement changes file identity.
3. **Write and sync** the full snapshot. Use `write_all` or a streaming serializer. Flush any `BufWriter`, check errors and call [`File::sync_all`](https://doc.rust-lang.org/std/fs/struct.File.html#method.sync_all) on the underlying file. On failure before publication abandon the temporary file and keep the old snapshot.
4. **Replace** with [`persist`](https://docs.rs/tempfile/latest/tempfile/struct.NamedTempFile.html#method.persist) or [`std::fs::rename`](https://doc.rust-lang.org/std/fs/fn.rename.html). Never delete the old file first. Open handles can still read it.
5. **Sync the [containing directory](https://man7.org/linux/man-pages/man2/fsync.2.html)** with `File::open(parent)?.sync_all()?`. On failure report the error and stage. The new file may be visible with durability uncertain. Reconcile before retrying.

- **Other platforms** — Verify replacement, open handles and persistence on Windows, network mounts and other backends. A cross-filesystem copy and delete loses atomicity.
- **Several files** — Independent renames can leave a mix of versions. Use a database transaction or publish one manifest naming durable, immutable files.
- **Restart** — Validate format, version and contents before serving. Follow the initialization contract for missing snapshots. Report corruption. Check for active writers before removing orphan temporary files. Modification time cannot prove commit.

## Handle an ambiguous commit

A timeout can come before or after commit. Query the authoritative store by operation ID or retry the same idempotent operation.

- **First attempt** — Assign a stable ID scoped to caller and operation. In one transaction enforce uniqueness, record the validated request and result, and apply the effect.
- **Retry / restart** — Reuse the ID. Return the stored result for identical input. Reject changed input. Keep records through the promised retry window.
- **External effect** — Record a pending message in the same transaction. A worker can crash after delivery before recording completion. The receiver must deduplicate or reconcile.

The [shared queue contract](../examples/store-contract.md) tests rollback and a lost reply on file-backed SQLite. Check [journal and synchronization settings](https://www.sqlite.org/pragma.html#pragma_synchronous) and deployed storage guarantees before promising power-loss durability.

## Test request identity

Suppose a thumbnail job stores `(width, height, format)` after mapping `"jpg"` and `"jpeg"` to the same format. Submit `(640, 480, "jpg")`. Retry with the same ID.

| Retry | Expect |
|---|---|
| Same input or `(640, 480, "jpeg")` | Original result, one job |
| Change only width to 800, only height to 600 or only format to `"png"` | Conflict in each case |
| Swap width and height to `(480, 640, "jpg")` | Conflict. Sorting the dimensions would hide the change |

Exercise every row at each supported boundary. Use a fresh store for each case. Keep the ID fixed and swap unequal fields without changing anything else.

- **Same atomic batch** — Submit the original and retry together. Expect one effect on replay. A conflict must undo both the effect and the new ID. Retry the corrected batch.
- **Separate calls** — Commit the original first. The same conflict must leave the first result intact. Retry the original and check for one effect.
- **Reopen** — If identity survives restart, repeat the separate-call cases after reopening. Check the stored result even after the work has completed.

See the [queue contract](../examples/store-contract.md) for the same assertions against memory and SQLite.

## Test recovery at the boundary

| Failure | Test |
|---|---|
| Write or flush | Inject short writes and flush errors with a [failing writer](../examples/failure-injection.md). Check the error and recovered state |
| Partial update | Fail between database writes or after replacement before directory sync. Check both error and state |
| Process death | Have a child signal the parent and block at the chosen step on a temporary store. Kill and reap it. Reopen in a fresh process and retry the original ID. Check permitted state, count visible effects and include an acknowledged operation that must survive |
| Power loss | Use a disposable storage or VM fault harness. A clean reopen runs destructors. Killing a process skips them but leaves OS caches intact |

Report which failure model the test exercised.
