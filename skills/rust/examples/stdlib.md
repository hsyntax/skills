# Roll back a write, split a byte slice and share a reader

Check the crate's [minimum Rust version](../references/cargo.md#minimum-rust-version-and-dependency-changes) first. On Rust 1.101 or newer, create a library. Replace `src/lib.rs` with the first block and save each remaining test in the indicated file.

```sh
cargo new --lib std_patterns
cd std_patterns
mkdir tests
```

## Roll back a partial append

Rust 1.100. A bad number must leave the original bytes intact. Save the length before the first push. On `?`, [`DropGuard`](https://doc.rust-lang.org/std/mem/struct.DropGuard.html) truncates the vector. Dismiss it only after the last successful parse. Truncation keeps the capacity. Cleanup must be infallible and depends on the guard being dropped. A process abort skips it.

```rust
#[test]
fn append_commits_the_whole_batch_or_keeps_the_prefix() {
    use std::mem::DropGuard;
    use std::num::ParseIntError;

    fn append(out: &mut Vec<u8>, fields: &[&str]) -> Result<(), ParseIntError> {
        let start = out.len();
        let mut batch = DropGuard::new(out, move |v| v.truncate(start));
        for field in fields {
            batch.push(field.parse()?);
        }
        let _ = DropGuard::dismiss(batch);
        Ok(())
    }

    let mut bytes = vec![7];
    assert!(append(&mut bytes, &["8", "bad"]).is_err());
    assert_eq!(&bytes[..], &[7]);
    append(&mut bytes, &["8", "9"]).unwrap();
    assert_eq!(&bytes[..], &[7, 8, 9]);
}
```

## Choose an allocator for one buffer

Rust 1.100. In `tests/buffer.rs`, the caller supplies the allocator. `System` bypasses a custom global allocator and can bypass its counters. Keep the default unless [measurements](../references/allocation-testing.md#enforce-a-hot-path-budget) justify a change.

```rust
#[test]
fn scratch_uses_the_callers_allocator() {
    use std::alloc::{Allocator, System};

    fn scratch<A: Allocator>(size: usize, alloc: A) -> Vec<u8, A> {
        Vec::with_capacity_in(size, alloc)
    }

    let buffer: Vec<u8, System> = scratch(64, System);
    assert!(buffer.is_empty());
    assert!(buffer.capacity() >= 64);
}
```

## Split at the first byte

Rust 1.101. In `tests/fields.rs`, keep the rest of the value, including any further separators. Both slices borrow the input. Missing and empty values differ.

```rust
#[test]
fn split_preserves_the_tail_and_empty_fields() {
    fn pair(line: &[u8]) -> Option<(&[u8], &[u8])> {
        line.split_once(|&byte| byte == b'=')
    }

    assert_eq!(pair(b"a=b=c"), Some((&b"a"[..], &b"b=c"[..])));
    assert_eq!(pair(b"="), Some((&b""[..], &b""[..])));
    assert_eq!(pair(b"a"), None);
}
```

## Share metadata while keeping the receiver exclusive

Rust 1.101. In `tests/reader.rs`, a shared reference can expose the name. Receiving still requires exclusive access to the reader. The trait bound catches an accidental return to a bare `Receiver` field.

```rust
#[test]
fn shared_reader_keeps_receive_exclusive() {
    use std::sync::{SyncView, mpsc};

    struct Reader {
        name: &'static str,
        inbox: SyncView<mpsc::Receiver<u8>>,
    }

    fn assert_sync<T: Sync>() {}
    assert_sync::<Reader>();

    let (tx, rx) = mpsc::channel();
    let mut reader = Reader {
        name: "events",
        inbox: SyncView::new(rx),
    };
    assert_eq!(reader.name, "events");
    tx.send(42).unwrap();
    assert_eq!(reader.inbox.as_mut().try_recv(), Ok(42));
}
```

Run `cargo test`. Check that all four tests ran.
