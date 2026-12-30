# Safety and trust boundaries

## Decide whether unsafe code is justified

Look for a safe operation with the same contract first. Use `get`, `chunks_exact`, `split_at_mut`, `copy_from_slice` or a reviewed wrapper when they cover the need. For an optimization, show where the safe version spends time and compare compiled release builds. Preserve existing `forbid(unsafe_code)` policies.

When a native interface or measured operation requires unsafe code, keep it in the smallest owning module. Write down the proof before implementing it.

1. Specify what every safe caller may supply, including empty inputs, aliases, panicking callbacks and early drops. Make invalid states unrepresentable or check them in release builds. A debug assertion cannot enforce a safety requirement.
2. For each unsafe operation, add a local `// SAFETY:` comment naming the invariant and where it is established. Document obligations on callers of a public unsafe function under `# Safety`. Keep explicit unsafe blocks even inside unsafe functions.
3. Track who owns each allocation, when references expire, what may move or reallocate, and which elements are initialized on every exit. Check length arithmetic before computing an address. A pointer cast alone establishes none of these facts.
4. Review safe methods together. A wrapper that returns a slice must prevent another safe method from freeing or mutating that storage while the slice lives. If a foreign call invalidates previous results, borrow the handle exclusively for the view's lifetime or copy before the next call.
5. For `unsafe impl Send` or `Sync`, justify moving, sharing, destruction and callbacks on every allowed thread. An opaque handle may require creation and destruction on the same thread. Keep such a handle with its owner and send requests to that owner.

## Review both sides of FFI

Check the actual header, target ABI, library version and features. Match calling convention, widths, alignment, signedness and ownership. Use generated bindings where the project has them. `#[repr(C)]` controls layout of the annotated type. Verify nested types and validate foreign integer tags before constructing Rust enums.

| Boundary | Check |
|---|---|
| Pointer and length | For [a borrowed slice](https://doc.rust-lang.org/std/slice/fn.from_raw_parts.html), prove alignment, one live allocation, initialized valid elements, no conflicting mutation, and a byte size at most `isize::MAX` with no address wrap. If the API allows null for zero length, handle that pair as an empty slice before constructing a reference |
| Output buffer | Check the documented capacity units and termination rules. Require the callee to respect capacity. Validate status and returned length before exposing initialized bytes. A length check after the call cannot repair an out-of-bounds write |
| Allocation | Pair each constructor with its matching release function, including error paths. Keep the library loaded for the whole handle lifetime. Do not adopt a foreign allocation with `Vec::from_raw_parts` without proving every allocator and layout requirement |
| Callback | Specify registration lifetime, reentrancy and permitted threads. Unregister and wait for in-flight callbacks before dropping their state. Keep panics and foreign exceptions inside their own runtime unless the [ABI and contract explicitly support unwinding](https://doc.rust-lang.org/nomicon/ffi.html#ffi-and-unwinding) |

Exercise the safe interface on empty, exact-capacity, oversized and failed operations. Never pass deliberately invalid pointers to an operation whose contract requires valid ones. With a supported nightly and the Miri component, run `cargo +nightly miri test -p PACKAGE --lib` on the Rust side. [Miri](https://github.com/rust-lang/miri) checks the executions it explores. Keep real native integration tests on supported targets and use the project's sanitizer jobs to cover native code.

## Dependencies that run during builds

Read changes to `build.rs`, procedural macros, native build tools and their transitive dependencies before running an unfamiliar build. [Build scripts](https://doc.rust-lang.org/cargo/reference/build-scripts.html) run on the host, even for cross builds. Check downloaded artifacts, source revisions, environment inputs and generated files. Review lockfile changes with the project's advisory and license checks. Use a disposable environment without production credentials for untrusted builds. Cargo's offline mode controls Cargo's own network use.

## TLS and secrets

- Reuse the application's approved client and TLS configuration. Inspect the resolved feature graph for the actual target. Record the backend, root source, server identity and any client identity the deployment requires. Test private roots, proxies and container images in the environment that supplies them.
- For [rustls](https://docs.rs/rustls/latest/rustls/crypto/struct.CryptoProvider.html), resolve provider choice at application startup or pass the provider explicitly to the builder. A reusable library should leave process-wide decisions to its caller. A crypto provider and a trust store serve different purposes.
- Preserve certificate chain and hostname checks. For a private test service, trust a dedicated test CA in the test client, use a matching name and verify that an untrusted issuer and a wrong hostname both fail. Keep production trust configuration separate.
- Use maintained protocol implementations and the project's secret store. Pass only the required credential to the adapter. Redact headers, query parameters, error chains and derived `Debug` output. Exercise failure logs with a marker secret and assert that it never appears.
