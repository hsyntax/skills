# Count records in a file

Start in the [frames library](streaming.md). Add a binary to the same package. The library owns decoding. The binary owns the path, size policy, buffering and exit status.

```sh
cargo add clap@4 --features derive
cargo add --dev tempfile@3
mkdir -p tests
```

Create `src/main.rs`. Keep the path in its native representation until displaying a diagnostic. Print a count only after the entire file passed validation.

```rust
use clap::Parser;
use std::fs::File;
use std::io::{self, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
struct Args {
    /// File of length-prefixed records (maximum payload 4096 bytes).
    path: PathBuf,
}

fn count(file: File) -> io::Result<u64> {
    let mut reader = BufReader::new(file);
    let mut buf = [0; 4096];
    let mut total = 0u64;
    while frames::next_frame(&mut reader, &mut buf)?.is_some() {
        total = total
            .checked_add(1)
            .ok_or_else(|| io::Error::other("count overflow"))?;
    }
    Ok(total)
}

fn main() -> ExitCode {
    let args = Args::parse();
    let total = match File::open(&args.path).and_then(count) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("{}: {e}", args.path.display());
            return ExitCode::FAILURE;
        }
    };
    let mut out = io::stdout().lock();
    if let Err(e) = writeln!(out, "{total}").and_then(|_| out.flush()) {
        eprintln!("stdout: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
```

Create `tests/cli.rs`. Exercise the built binary with a real path, including a space. Keep arguments separate and assert on stdout, stderr and status independently.

```rust
use std::process::Command;

#[test]
fn counts_records_and_rejects_a_truncated_tail() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample data");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_frames"))
            .arg(&path)
            .output()
            .unwrap()
    };
    std::fs::write(&path, b"\0\x01x\0\0").unwrap();
    let success = run();
    assert!(success.status.success());
    assert_eq!(success.stdout, b"2\n");
    assert!(success.stderr.is_empty());

    std::fs::write(&path, b"\0\x01x\0").unwrap();
    let bad = run();
    assert!(!bad.status.success());
    assert!(bad.stdout.is_empty());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("sample data"));
}

#[test]
fn missing_path_is_a_usage_error() {
    let out = Command::new(env!("CARGO_BIN_EXE_frames")).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(!out.stderr.is_empty());
}
```

Run `cargo test` for both layers or `cargo test --test cli` for the process boundary. Try `cargo run -- --help`. For complex option combinations, add faster parser tests with `Args::try_parse_from` before starting a child process.
