# Fuzz a run counter

Compare a byte counter with slice grouping in a local library. Use a supported Linux or macOS host, nightly Rust, a C++ compiler and `cargo-fuzz`. See the [Rust Fuzz Book](https://rust-fuzz.github.io/book/cargo-fuzz/tutorial.html). Keep the default toolchain.

Install missing tools with `rustup toolchain install nightly --profile minimal` and `cargo install cargo-fuzz --locked`. Start in an empty directory.

```sh
cargo new --lib runs
cd runs
cargo +nightly fuzz init -t longest
```

Replace `src/lib.rs`. Return the longest run of equal bytes, or zero for empty input.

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

Replace `fuzz/fuzz_targets/longest.rs`. Assert agreement on every input. A wrong answer alone must fail the target.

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

Run the tests, seed the corpus and bound the run.

```sh
cargo test
mkdir -p fuzz/corpus/longest
printf 'abbccc' > fuzz/corpus/longest/trailing
cargo +nightly fuzz run longest -- -runs=10000 -max_len=256
```

Replay with `cargo +nightly fuzz run longest fuzz/corpus/longest/trailing`. On failure, use the reported artifact path. Minimize with `cargo +nightly fuzz tmin longest ARTIFACT`. Replay the reduced input and keep it with its expected result as a regression test. Record the toolchain, target, options and input. A clean run covers only the inputs tried.
