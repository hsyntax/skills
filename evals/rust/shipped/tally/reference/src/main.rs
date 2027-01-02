use std::io::{self, BufWriter, Read, Write};
use std::process::ExitCode;

// The binary picks the allocator. The library works with any.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn run() -> Result<(), String> {
    let threads = match std::env::args().nth(1) {
        Some(text) => text
            .parse()
            .map_err(|_| format!("bad thread count {text:?}"))?,
        None => 1,
    };
    let mut input = String::new();
    io::stdin()
        .lock()
        .read_to_string(&mut input)
        .map_err(|error| format!("stdin: {error}"))?;
    let rows = tally::tally(&input, threads)
        .map_err(|tally::BadLine(line)| format!("line {line}: not a request"))?;
    let mut out = BufWriter::new(io::stdout().lock());
    rows.iter()
        .try_for_each(|row| {
            writeln!(
                out,
                "{}\t{}\t{}\t{}",
                row.user, row.requests, row.bytes, row.tags
            )
        })
        .and_then(|()| out.flush())
        .map_err(|error| format!("stdout: {error}"))
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("tally: {message}");
            ExitCode::FAILURE
        }
    }
}
