use std::process::ExitCode;

fn main() -> ExitCode {
    match decode::summarize(std::io::stdin().lock()) {
        Ok(stats) => {
            for row in stats {
                println!(
                    "{} {} {} {} {}",
                    row.sensor, row.count, row.min, row.max, row.sum
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("decode: {error:?}");
            ExitCode::FAILURE
        }
    }
}
