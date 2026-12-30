# Build the configuration that ships

## Locate the contract

Start with `rustc -Vv`, `cargo -V` and `rustup show active-toolchain` for a rustup installation. Look for the nearest toolchain override, workspace manifest, `.cargo/config.toml`, CI commands and release scripts. Record the package, binary or library, target triple, features, profile and lockfile policy. Reproduce from the same working directory as CI. Cargo discovers configuration from the invocation directory and its ancestors.

Use `cargo metadata --format-version 1 --no-deps` to identify members, default members, targets, features and manifest paths. A command from a workspace root may select only the default members. Narrow with `-p PACKAGE` and select `--lib`, `--bin NAME` or `--test NAME` when reproducing. `--all-targets` includes examples, tests and benches for the selected platform. Cross-compilation requires `--target TRIPLE`.

## Change a workspace deliberately

- Keep a library and a thin executable in one package when they ship together. See [frames](../examples/streaming.md) and [its CLI](../examples/file-cli.md). Split out a member for independent consumers, a distinct feature or target boundary, or separate releases. Check reverse dependencies with `cargo tree --workspace -i PACKAGE`.
- Put shared version requirements in `[workspace.dependencies]`. Members opt in with `workspace = true` and can request additional features. Set `default-features = false` at the shared declaration when members need a minimal baseline. Keep optionality on the member dependency. Define profiles and workspace-wide overrides at the root.
- Preserve the workspace [resolver](https://doc.rust-lang.org/cargo/reference/resolver.html). A virtual workspace has no root package edition to infer it from. Specify it explicitly for a new virtual workspace. Resolver 3 requires Cargo 1.84 or newer and favors compatible Rust versions when resolving dependencies. Still test the selected versions on the minimum toolchain.

## Debug a feature mismatch

Suppose a JSON adapter should be optional. In a package that owns its dependency declaration, expose the capability under a deliberate name. To try this in isolation, create a library.

```sh
cargo new --lib adapter
cd adapter
```

Replace the empty `[dependencies]` section in `Cargo.toml` with the following sections.

```toml
[dependencies]
serde_json = { version = "1", optional = true }

[features]
json = ["dep:serde_json"]
```

Gate the adapter, its imports, re-exports and feature-specific tests together with `#[cfg(feature = "json")]`. Both branches of `if cfg!(feature = "json")` still type-check. Use `dep:` when supported by the project's MSRV to suppress the implicit dependency feature. Forward an optional dependency's feature with `dependency?/feature` if forwarding should leave the dependency optional.

Replace `src/lib.rs`. Keep the core usable without the adapter. Run a feature-specific test so a missing gate or misspelled feature cannot silently skip the new path.

```rust
pub fn valid_port(value: u16) -> Option<u16> {
    (value != 0).then_some(value)
}

#[cfg(feature = "json")]
pub fn read_port(input: &[u8]) -> serde_json::Result<Option<u16>> {
    serde_json::from_slice(input).map(valid_port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero() {
        assert_eq!(valid_port(0), None);
        assert_eq!(valid_port(1), Some(1));
    }

    #[cfg(feature = "json")]
    #[test]
    fn decodes_json() {
        assert_eq!(read_port(b"443").unwrap(), Some(443));
        assert_eq!(read_port(b"0").unwrap(), None);
        assert!(read_port(b"65536").is_err());
    }
}
```

Exercise the consumer on its own before testing the workspace. Substitute `adapter` for `PACKAGE` here. Expect only `rejects_zero` in the default and minimal builds, and both tests with `json` enabled.

```sh
cargo check -p PACKAGE --lib --no-default-features
cargo test -p PACKAGE --no-default-features
cargo test -p PACKAGE --no-default-features --features json
cargo test -p PACKAGE
cargo tree -p PACKAGE -e features --no-default-features --features json
```

If the workspace passes but a standalone build fails, another member or a dev-dependency may be supplying a feature. Run `cargo tree -e features -i CRATE` with the same package, target and features as the failing build. Declare each required feature on the dependency that uses it. A `--no-default-features` flag disables defaults for selected packages. It cannot undo another dependency edge requesting defaults.

Prefer additive [features](https://doc.rust-lang.org/cargo/reference/features.html). Check `--all-features` when the union is supported. Test exclusive backends in separate commands and verify unsupported combinations fail with a clear diagnostic. Keep a plain library build in the matrix even when all tests pass. For a public library, test a small downstream consumer with only its documented dependencies.

## Minimum Rust version and dependency changes

Read `package.rust-version` including workspace inheritance. Check syntax, standard library API stabilization, dependency requirements and lockfile format against that version. With an installed toolchain, run `cargo +VERSION check -p PACKAGE --lib --locked` for a locked library build and exercise the supported features. Test the CLI or service binary too if it shares that promise. Keep the edition, resolver and MSRV as separate review decisions.

Inspect `cargo tree -d` before a broad update. If a specific transitive version needs changing, try `cargo update -p CRATE@OLD --precise NEW` within existing constraints. Review the dependency and checksum diff and recheck affected consumers. A library's lockfile controls its own build. Downstream applications resolve their own graph.

## Cross-compile and release

1. Confirm [target support](https://doc.rust-lang.org/rustc/platform-support.html). With rustup, check `rustup target list --installed` and add the required target when available. A Rust standard library for the target does not supply the platform linker, SDK, system headers or native libraries.
2. Run `cargo check --target TRIPLE -p PACKAGE` with deployment features. For a native dependency, inspect `cargo build -vv` locally for the selected linker, search paths and target libraries. Redact sensitive values before sharing logs. Build scripts execute on the host and should inspect `TARGET` and `CARGO_CFG_*` for target properties.
3. Link the actual binary with `cargo build --locked --release --target TRIPLE -p PACKAGE --bin NAME`, adapting the [profile](performance.md#build-profiles) and features to production. Run on the target or a configured runner. Check startup, a representative request and a failure case with production-like paths and TLS roots. Report compile-only coverage explicitly.
4. For a published crate, inspect `cargo package --list -p PACKAGE` and run `cargo publish --dry-run -p PACKAGE` against the intended registry configuration. Verify generated inputs, public docs and a downstream build. For a binary, record source revision, lockfile, toolchain, target, build environment and artifact digest. `--locked` prevents lockfile changes. Bit-for-bit reproducibility also depends on native tools, embedded paths, timestamps and build inputs.
