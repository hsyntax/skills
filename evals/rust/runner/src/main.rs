//! Runs one command and prints its wall time, peak resident memory and exit status.
//!
//! A child inherits the memory high-water mark of the process that spawned it, so
//! the grader measures through this small program instead of the Python driver.
//!
//! Usage: `runner BINARY STDIN STDOUT [ARGS...]`, printing `nanoseconds KiB status`.

use std::fs::File;
use std::process::{Command, Stdio};
use std::time::Instant;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let binary = args.next().expect("binary");
    let input = File::open(args.next().expect("stdin path")).expect("open stdin");
    let output = File::create(args.next().expect("stdout path")).expect("create stdout");
    let start = Instant::now();
    let status = Command::new(binary)
        .args(args)
        .stdin(input)
        .stdout(output)
        .stderr(Stdio::null())
        .status()
        .expect("spawn");
    let elapsed = start.elapsed().as_nanos();
    // SAFETY: `getrusage` fills the struct we pass and reads nothing else.
    let usage = unsafe {
        let mut usage = std::mem::zeroed::<libc::rusage>();
        assert_eq!(libc::getrusage(libc::RUSAGE_CHILDREN, &mut usage), 0);
        usage
    };
    // A signal has no exit code. Report it as a failure.
    println!(
        "{elapsed} {} {}",
        usage.ru_maxrss,
        status.code().unwrap_or(-1)
    );
}
