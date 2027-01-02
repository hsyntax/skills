use std::io::Read;
use std::process::ExitCode;

fn main() -> ExitCode {
    let threads = std::env::args()
        .nth(1)
        .map_or(1, |text| text.parse().unwrap());
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    match tally::tally(&input, threads) {
        Ok(rows) => {
            for row in rows {
                println!(
                    "{}\t{}\t{}\t{}",
                    row.user, row.requests, row.bytes, row.tags
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("tally: {error:?}");
            ExitCode::FAILURE
        }
    }
}
