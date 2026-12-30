# Fuzz a run counter

Check a small pure function against an independent calculation. This example uses a local toy library with no external services. Follow the [Rust Fuzz Book](https://rust-fuzz.github.io/book/cargo-fuzz/tutorial.html) for platform prerequisites. Use a supported Linux or macOS host, nightly Rust, a C++ compiler and `cargo-fuzz`. Keep the project's default toolchain intact.

If the tools are missing, install them once with `rustup toolchain install nightly --profile minimal` and `cargo install cargo-fuzz --locked`. For this exercise start in an empty directory.

```sh
cargo new --lib runs
cd runs
cargo +nightly fuzz init -t longest
```

Replace `src/lib.rs` with a function that returns the longest consecutive run of equal bytes. Empty input has no runs.

```rust
pub fn longest(bytes: &[u8]) -> usize {
    let mut best = 0;
    let mut current = 0;
    let mut previous = None;
    for &byte in bytes {
        current = if previous == Some(byte) {
            current + 1
        } else {
            1
        };
        best = best.max(current);
        previous = Some(byte);
    }
    best
}

#[test]
fn includes_the_final_run() {
    assert_eq!(longest(b""), 0);
    assert_eq!(longest(b"abbccc"), 3);
}
```

Replace `fuzz/fuzz_targets/longest.rs` with this target. It compares the running counter with slice grouping. A disagreement fails even when neither implementation panics on its own.

```rust
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let expected = bytes
        .chunk_by(|a, b| a == b)
        .map(<[u8]>::len)
        .max()
        .unwrap_or(0);
    assert_eq!(runs::longest(bytes), expected);
});
```

Run the examples first, seed the corpus, then set a finite budget for a quick check.

```sh
cargo test
mkdir -p fuzz/corpus/longest
printf 'abbccc' > fuzz/corpus/longest/trailing
cargo +nightly fuzz run longest -- -runs=10000 -max_len=256
```

To replay a single input, run `cargo +nightly fuzz run longest fuzz/corpus/longest/trailing`. On failure, substitute the reported artifact path. Minimize it with `cargo +nightly fuzz tmin longest ARTIFACT`, rerun the reduced case, and turn that input and expected result into a regular regression test. Record the toolchain, target, options and input. A clean run only describes the inputs tried.
