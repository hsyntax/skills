use std::io::{self, BufWriter, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    // Validate the whole stream before the first byte of output.
    let stats = match decode::summarize(io::stdin().lock()) {
        Ok(stats) => stats,
        Err(error) => {
            eprintln!("decode: {error:?}");
            return ExitCode::FAILURE;
        }
    };
    let mut out = BufWriter::new(io::stdout().lock());
    let written = stats.iter().try_for_each(|row| {
        writeln!(
            out,
            "{} {} {} {} {}",
            row.sensor, row.count, row.min, row.max, row.sum
        )
    });
    if let Err(error) = written.and_then(|()| out.flush()) {
        eprintln!("decode: stdout: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
