use std::io::{self, BufWriter, Read, Write};
use std::process::ExitCode;

fn run() -> Result<(), String> {
    let threads = match std::env::args().nth(1) {
        Some(text) => text
            .parse()
            .map_err(|_| format!("bad thread count {text:?}"))?,
        None => 1,
    };
    let mut script = String::new();
    io::stdin()
        .lock()
        .read_to_string(&mut script)
        .map_err(|error| format!("stdin: {error}"))?;
    let batches = routes::replay(&routes::Router::new(), &script, threads)
        .map_err(|routes::BadLine(line)| format!("line {line}: not a valid command"))?;
    let mut out = BufWriter::new(io::stdout().lock());
    batches
        .iter()
        .try_for_each(|batch| writeln!(out, "{} {}", batch.hits, batch.sum))
        .and_then(|()| out.flush())
        .map_err(|error| format!("stdout: {error}"))
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("routes: {message}");
            ExitCode::FAILURE
        }
    }
}
