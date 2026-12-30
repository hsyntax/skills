# Recover from interrupted writes

Before writing code, specify the unit of change, which failures it must survive and when a caller may treat it as committed. A completed write, visibility to another reader and survival after power loss are separate promises. Identify the existing storage engine or file format that owns recovery.

## Replace one file

For a complete snapshot in an application-controlled directory on a local Linux filesystem that supports atomic replacement and directory sync, use this sequence.

1. Serialize competing writers if a read-modify-write must preserve both updates. A rename alone allows the last publisher to overwrite earlier changes.
2. Create a unique temporary file **in the destination directory** with exclusive creation, such as `tempfile::NamedTempFile::new_in`. Set required permissions and metadata on the new file. Replacing a path also replaces the file's identity.
3. Write the complete snapshot with `write_all` or a streaming serializer. Explicitly flush any `BufWriter`, check errors and call [`File::sync_all`](https://doc.rust-lang.org/std/fs/struct.File.html#method.sync_all) on the underlying file. On failure before publication, abandon the temporary file. Leave the previous snapshot in place.
4. Use [`persist`](https://docs.rs/tempfile/latest/tempfile/struct.NamedTempFile.html#method.persist) or [`std::fs::rename`](https://doc.rust-lang.org/std/fs/fn.rename.html) to replace the destination in one operation. Never delete the old file first. Existing open handles can still read the previous file.
5. Sync the [containing directory](https://man7.org/linux/man-pages/man2/fsync.2.html) with `File::open(parent)?.sync_all()?` on this platform. If this fails after replacement, the new snapshot may already be visible and its durability is uncertain. Preserve the error and report the publication stage so callers can reconcile before retrying.

Verify replacement semantics, open-handle restrictions and persistence guarantees separately on Windows, network mounts and other storage backends. A cross-filesystem copy followed by deletion loses atomic replacement. Multiple independent renames cannot commit several files together. Use the existing database transaction or publish one manifest pointing to already durable, immutable files.

On restart, validate the published format, version and contents before serving it. Treat a missing snapshot according to the initialization contract. Surface corruption instead of silently resetting state. Discard orphan temporary files only after ruling out active writers. A recent modification time cannot establish that a snapshot was committed.

## Handle an ambiguous commit

Assign a stable operation ID before the first attempt and reuse it across retries and process restarts. Scope it to the caller and operation. Within one transaction, enforce uniqueness, record the validated request and result, and apply the effect. On a replay, return the stored result for identical input and reject changed input with the same ID. Retain records through the promised retry window.

A timeout after commit can look identical to a timeout before commit. Query the authoritative store by ID or repeat the same idempotent operation. For an external effect, record a pending message in the same transaction and let a worker deliver it. A crash after delivery but before marking it complete can cause redelivery. The receiving system must deduplicate or provide a reconciliation mechanism.

The [shared queue contract](../examples/store-contract.md) exercises rollback and a lost reply with a file-backed SQLite database. Check the deployed engine's [journal and synchronization settings](https://www.sqlite.org/pragma.html#pragma_synchronous) and storage guarantees before promising power-loss durability.

## Test recovery at the boundary

- Inject short writes and flush errors with a [failing writer](../examples/failure-injection.md). Also inject failure between the first and second database write, or after replacement but before directory sync. Assert both the returned error and the recovered state.
- To test process death, start a child against a temporary store. Have it signal the parent at a specific boundary and block there. Terminate and reap the child, reopen the same store from a fresh process and retry the original ID. Assert the permitted state at that boundary and count visible effects. Include an acknowledged operation that must survive.
- A clean reopen runs destructors. Killing a process skips them but leaves OS caches intact. Testing power loss requires a suitable disposable storage or VM fault harness. Report which failure model the test exercised.
