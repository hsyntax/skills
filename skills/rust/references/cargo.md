# Build the configuration that ships

## Locate the contract

Run from CI's working directory. Cargo reads configuration there and in ancestor directories. Check the toolchain override, workspace manifest, `.cargo/config.toml`, CI commands and release scripts.

| Need | Check |
|---|---|
| Toolchain | `rustc -Vv`, `cargo -V`, with rustup also `rustup show active-toolchain` |
| Members, default members, targets, features, manifest paths | `cargo metadata --format-version 1 --no-deps`. The workspace root may select only default members |
| Reproduction | `-p PACKAGE` with `--lib`, `--bin NAME` or `--test NAME`. Match features, profile, lockfile policy and target triple |
| Platform | `--all-targets` includes examples, tests and benches for the selected platform. Cross-compile with `--target TRIPLE` |

## Check the active profile

On Cargo 1.101+, [`build.profile`](https://doc.rust-lang.org/cargo/reference/config.html#buildprofile) in `.cargo/config.toml` or `CARGO_BUILD_PROFILE` can override command defaults. Check parent directories and Cargo home too. With `build.profile = "release"`, even `cargo test` uses release settings and normally skips debug assertions. Use `cargo test --profile test` to restore the test profile.

An explicit `--profile NAME` or `--release` wins. Use these flags when supporting Cargo 1.100 or earlier, which ignores the new default. Check the `Finished` line. Define the profile settings in the workspace root `Cargo.toml` under `[profile.NAME]`.

## Change a workspace deliberately

- **Package** — Ship a library and thin binary together ([frames](../examples/streaming.md) and [its CLI](../examples/file-cli.md)). Split members for independent consumers, targets, feature boundaries or releases. Check callers with `cargo tree --workspace -i PACKAGE`.
- **Root** — Put profiles, [`[workspace.lints]`](defaults.md#lints), workspace overrides and shared versions here. Set `default-features = false` in `[workspace.dependencies]` for a minimal baseline. Members opt in with `workspace = true`, add features and set optionality locally.
- **Resolver** — Keep the workspace [resolver](https://doc.rust-lang.org/cargo/reference/resolver.html). Set it explicitly in new virtual workspaces (no root edition to infer it from). Resolver 3 requires Cargo 1.84+ and favors Rust-compatible dependencies. Test resolved versions on the minimum toolchain.

## Debug a feature mismatch

Make JSON optional. Keep `valid_port` available in every build.

```sh
cargo new --lib adapter
cd adapter
```

Replace the empty `[dependencies]` in `Cargo.toml`.

```toml
[dependencies]
serde_json = { version = "1", optional = true }

[features]
json = ["dep:serde_json"]
```

`dep:` suppresses the implicit dependency feature. Check MSRV support. Use `dependency?/feature` to forward a feature only when the optional dependency is enabled.

Replace `src/lib.rs`. Gate the adapter, imports, re-exports and tests with `#[cfg(feature = "json")]`. Both branches of `if cfg!(feature = "json")` still type-check.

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

Run the consumer alone first. Substitute `adapter` for `PACKAGE`. Expect only `rejects_zero` in minimal and default builds. Check that `decodes_json` also runs with `json`.

```sh
cargo check -p PACKAGE --lib --no-default-features
cargo test -p PACKAGE --no-default-features
cargo test -p PACKAGE --no-default-features --features json
cargo test -p PACKAGE
cargo tree -p PACKAGE -e features --no-default-features --features json
```

- **Only the workspace passes** — A member or dev-dependency may enable a missing feature. Run `cargo tree -e features -i CRATE` with the failing package, target and features. Request each required feature directly. `--no-default-features` disables selected packages' defaults. Another dependency can still request them.
- **Feature combinations** — Prefer additive [features](https://doc.rust-lang.org/cargo/reference/features.html). Check `--all-features` if supported, or each feature alone with [`cargo-hack`](crates.md#tooling). Test exclusive backends separately. Check unsupported combinations fail clearly.
- **Library** — Keep a plain library build alongside tests. For a public API, build a downstream caller with just the documented dependencies.

## Minimum Rust version and dependency changes

- **MSRV** — Read `package.rust-version`, including inheritance. Check syntax, standard library stabilization, dependencies, Cargo configuration keys and lockfile format. With the toolchain installed, run `cargo +VERSION check -p PACKAGE --lib --locked`. Exercise supported features and any binaries covered by the promise. Review edition, resolver and MSRV separately.
- **Update** — Inspect `cargo tree -d` before broad changes. For one transitive version try `cargo update -p CRATE@OLD --precise NEW` within existing constraints. Review dependencies and checksums in the diff. Recheck consumers. A library's lockfile controls its own build. Downstream apps resolve independently.

## Cross-compile and release

1. **Toolchain** — Check [target support](https://doc.rust-lang.org/rustc/platform-support.html) and `rustup target list --installed`. Add the target if available. Supply its linker, SDK, headers and native libraries separately.
2. **Check** — Run `cargo check --target TRIPLE -p PACKAGE` with deployment features. Inspect `cargo build -vv` locally for linker, search paths and native libraries. Redact sensitive logs. Host build scripts read `TARGET` and `CARGO_CFG_*` for target properties.
3. **Link** — Run `cargo build --locked --release --target TRIPLE -p PACKAGE --bin NAME` with the production [profile](performance.md#build-profiles) and features. On target or a configured runner, test startup, a request and a failure with deployment paths and TLS roots. Report compile-only coverage.
4. **Crate** — Inspect `cargo package --list -p PACKAGE`. Run `cargo publish --dry-run -p PACKAGE` with the intended registry configuration. Verify generated inputs, public docs and a downstream build.
5. **Binary** — Record source revision, lockfile, toolchain, target, build environment and artifact digest. `--locked` prevents lockfile changes. Bit-for-bit reproducibility also depends on native tools, embedded paths, timestamps and build inputs.
