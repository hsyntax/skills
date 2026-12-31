# Explicit telemetry exercise

Use this fixture for instruction following and worked-example reuse. It deliberately names constraints, supplies libraries and resembles the skill's examples. Use the [pilot](README.md) to study less prescriptive tasks.

Run from the repository root with Python 3.10+, rustup and stable Rust on Linux. Update stable and fetch dependencies before an offline run. See [build storage](README.md#keep-builds-small). Keep the two agents in separate disposable environments without credentials. The grader runs their code and tests. A temporary directory alone does not isolate untrusted code.

```sh
rustup toolchain install stable --profile minimal --component clippy,rustfmt --no-self-update
python3 -B evals/rust/grade.py --check-starter --timing
python3 -B evals/rust/grade.py --check-reference --timing
pair=$(mktemp -d)
cp -R evals/rust/starter "$pair/a"
cp -R evals/rust/starter "$pair/b"
```

Give each agent only its assigned folder. Use the same request, “Implement TASK.md in this crate.” Enable the Rust skill only in the treatment. Keep the [positive reference](reference/src/lib.rs), [independent checks](contracts.rs), previous runs and reviewer notes outside their workspaces. Preserve each patch and verification log. Run the following after both agents finish.

```sh
python3 -B evals/rust/grade.py --solution "$pair/a" --timing
python3 -B evals/rust/grade.py --solution "$pair/b" --timing
```

## Interpret results

- **Controls.** The starter must preserve its legacy test and exhibit the expected defects. Real threads may miss a race, so the Loom run must expose it. The reference overlays one source file on the same locked fixture and must pass all six cases.
- **Scoring.** The candidate's own tests must run and pass with default features and with `model`, including `tests::legacy_path`. A failure still allows independent checks to run, with a nonzero final exit. Each of the six cases earns one point only if it passes default debug and release checks. Claim must also pass Loom in release. A missing independent test, timeout or failed build of the grading target is an incomplete evaluation. Each Cargo command has a 300-second timeout.
- **Timing.** The optional default-feature release binary uses a stable-sort oracle before timing. It runs on the starter baseline and on solutions with passing ranking checks, even if unrelated cases fail. The binary has no allocation counter. Alternate order on a quiet machine and retain the five samples of 20 calls per input shape. Timings are advisory.
- **Memory.** The separate contracts binary reports cumulative requests and peak live heap bytes during ranking on the caller thread. The 1 KiB limit applies to peak live bytes. Inspect the code for bounded growth, excessive churn, retained memory and unobserved worker allocations.

Keep review evidence separate from the six automated points. Check that the production retry path uses the tested delays. The grader checks minimum intervals, while injected unit tests should confirm exact delays and no final wait. Reject a lone weak compare-and-exchange without a retry loop. Loom 0.7.3 treats it like strong compare-and-exchange and misses spurious failure. Check that both route prefixes use the same mapping, and that regressions protect ordering, borrowing, spill and error boundaries.
