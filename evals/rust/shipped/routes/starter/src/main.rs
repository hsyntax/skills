use std::io::Read;
use std::process::ExitCode;

fn main() -> ExitCode {
    let threads = std::env::args()
        .nth(1)
        .map_or(1, |text| text.parse().unwrap());
    let mut script = String::new();
    std::io::stdin().read_to_string(&mut script).unwrap();
    match routes::replay(&routes::Router::new(), &script, threads) {
        Ok(batches) => {
            for batch in batches {
                println!("{} {}", batch.hits, batch.sum);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("routes: {error:?}");
            ExitCode::FAILURE
        }
    }
}
