// Separate default-feature binary. Do not link the counting allocator here.
mod workloads;
use std::hint::black_box;
use std::time::Instant;
use telemetry::best_three;

#[test]
fn timing() {
    for (name, input) in workloads::workloads(100_000) {
        assert_eq!(best_three(&input), workloads::oracle(&input));
        for _ in 0..5 {
            let start = Instant::now();
            for _ in 0..20 {
                black_box(best_three(black_box(&input)));
            }
            eprintln!("{name} ns/call: {}", start.elapsed().as_nanos() / 20);
        }
    }
}
