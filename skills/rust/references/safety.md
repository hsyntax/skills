# Safety and trust boundaries

## Decide whether unsafe code is justified

Try `get`, `chunks_exact`, `split_at_mut`, `copy_from_slice`, `from_le_bytes` or a reviewed safe wrapper. To view bytes as a struct or cast between plain-data slices, derive [`zerocopy` or `bytemuck`](crates.md#bytes-and-wire-formats) traits. They check size, alignment and padding at compile time or return an error. For speed, profile the safe version and compare release builds. Respect `forbid(unsafe_code)` and set it in [new crates](defaults.md#lints) without FFI.

For FFI or a measured need, confine `unsafe` to the smallest owning module. Write the proof first.

| Scope | Prove |
|---|---|
| Safe caller | Handle empty inputs, aliases, panicking callbacks and early drops. Exclude invalid states by construction or check in release builds. A debug assertion can disappear |
| Each operation | Use an explicit unsafe block even inside an unsafe function. Say which invariant holds and where it was established in a local `// SAFETY:` comment. Document caller obligations under `# Safety` on public unsafe functions |
| Storage | Track allocation owners, reference lifetimes, moves, reallocation and initialized elements on every exit. Check length arithmetic before computing addresses. A pointer cast proves none of this |
| Other safe methods | Prevent freeing or conflicting mutation while a returned slice lives. If the next foreign call invalidates the view, borrow the handle exclusively for that lifetime or copy first |
| `unsafe impl Send` or `Sync` | Justify moves, sharing, destruction and callbacks on every permitted thread. For a handle tied to its creating thread, send requests to the owner and destroy it there |

## Review both sides of FFI

Check the header, target ABI, library version and features. Match calling convention, widths, alignment, signedness and ownership. Reuse generated bindings. `#[repr(C)]` controls the annotated type's layout. Check nested types separately. Validate integer tags before constructing Rust enums.

| Boundary | Check |
|---|---|
| Pointer and length | If null plus zero means empty, return `&[]` before forming a reference from the pointer. For [a borrowed slice](https://doc.rust-lang.org/std/slice/fn.from_raw_parts.html), prove non-null, aligned storage in one live allocation, valid initialized elements, no conflicting mutation, at most `isize::MAX` bytes and no address wrap |
| Output buffer | Check capacity units and terminators. The callee must respect capacity. A later check cannot repair an overrun. Check status and length before exposing initialized bytes |
| Allocation | Match constructors to release functions even on error. Keep the library loaded while handles live. Prove all allocator and layout requirements before `Vec::from_raw_parts` on foreign memory |
| Callback | Specify registration lifetime, reentrancy and allowed threads. Unregister and wait for in-flight calls before freeing state. Contain panics and foreign exceptions in their runtimes unless the [ABI and contract explicitly support unwinding](https://doc.rust-lang.org/nomicon/ffi.html#ffi-and-unwinding) |

Test the safe interface with empty, exact-capacity and oversized inputs. Exercise errors without violating pointer preconditions.

- **Rust** — With a supported nightly and the Miri component, run `cargo +nightly miri test -p PACKAGE --lib`. [Miri](https://github.com/rust-lang/miri) checks only explored executions.
- **Native** — Keep integration tests on supported targets and run the project's sanitizers.

## Dependencies that run during builds

[Build scripts](https://doc.rust-lang.org/cargo/reference/build-scripts.html) run on the host, even for cross builds. Before an unfamiliar build, review changes to `build.rs`, procedural macros, native tools and their transitive dependencies. Check downloads, revisions, environment inputs and generated files. Run advisory and license checks on lockfile changes ([`cargo-deny`](crates.md#tooling)).

Use a disposable environment without production credentials for untrusted builds. Cargo's offline mode controls only Cargo's own network access.

## TLS and secrets

- **Client** — Reuse approved clients and TLS settings. Check the target's resolved features, backend, root source, server identity and required client identity. Test private roots, proxies and container images where deployed.
- **Provider** — For [rustls](https://docs.rs/rustls/latest/rustls/crypto/struct.CryptoProvider.html), choose at app startup or pass the provider to the builder. Leave process-wide choices to the application. Configure trusted roots separately.
- **Verification** — Keep chain and hostname checks. Trust a dedicated test CA only in the test client. Check a matching name succeeds, then reject an untrusted issuer and a wrong hostname independently.
- **Secrets** — Use maintained protocol implementations and the project secret store. Give the adapter only the credential it needs. Redact headers, query parameters, error chains and derived `Debug` output. Trigger failures with a marker secret and assert it never appears in logs.
