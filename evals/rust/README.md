# Evaluating the Rust skill

Run the implementation pilot to see which engineering choices change when the same model gets the skill. Use [activation probes](activation/README.md) to check whether a host selects it. The [telemetry exercise](LEGACY.md) separately tests compliance with an explicit specification, including Loom and inline storage.

The [first paired pilot](results/415/README.md) includes task scores, workload measurements and an analysis of where the rubric failed to distinguish solutions.

All evaluation material lives outside the installed skill. Keep the grading checkout away from agents solving tasks. Cargo executes submitted code, including tests. Run unfamiliar submissions inside disposable, credential-free workers with resource limits. The local timeout and temporary copies provide no sandbox.

## Verify the grader

Use 64-bit Linux, Python 3.11+ and rustup. Run from the repository root.

```sh
rustup toolchain install 1.99.1 --profile minimal --component clippy,rustfmt
python3 -B -m unittest discover -s evals/rust
python3 -B evals/rust/activation/probe.py self-test
python3 -B evals/rust/grade.py --check-starter --timing
python3 -B evals/rust/grade.py --check-reference --timing
out=$(mktemp -d)
mkdir "$out/grades"
python3 -B evals/rust/pilot.py --controls --output "$out/grades/reference.json"
python3 -B evals/rust/regressions.py
```

The first run populates Cargo's cache. Use `CARGO_NET_OFFLINE=true` after that. CI runs these checks without agents. The pilot validates five failing starters, five working references, ten injected regressions, and two workloads per task. The starter must fail assertions in both profiles. The reference tests and independent contracts must each catch both defects. Reference formatting, Clippy, heap limits and workload answers must pass. CI has no speed threshold.

The [grader regression suite](regressions.py) also runs five deliberately damaged submissions. It checks for tests that miss both mutations, a missing legacy test, a release-only error, a changed lockfile and an uncompilable library. A fault in one task must preserve results for the other four.

| Task | What the user describes | What the operator measures |
| --- | --- | --- |
| [feed](tasks/feed/prompt.md) | Gateway wire format | Field grammar, integer bounds, borrowing and allocations |
| [frame-log](tasks/frame-log/prompt.md) | Incorrect totals on chunked reads | Interrupted reads, truncation, error identity and bounded storage |
| [lease](tasks/lease/prompt.md) | Overlapping dispatch reservations | Concurrent ownership, rejection near overflow, exhausted fast path |
| [reconcile](tasks/reconcile/prompt.md) | Retransmitted billing events | Mapping reuse, conflict order, overflow, memory under heavy replay |
| [window](tasks/window/prompt.md) | Slow dashboard query | Exhaustive small cases, tie handling, wide sums and linear work |

Each task has a `prompt.md`, a locked `starter/`, a `reference/src/lib.rs` overlay, independent `contracts.rs`, `workload.rs`, two `mutations/` and a `rubric.toml`. The five tasks use only the standard library. This isolates API and implementation decisions, and leaves dependency selection to separate exercises.

## Run a paired pilot

```sh
python3 -B evals/rust/prepare.py "$out/trial" --seed 415
```

1. Keep `assignments.json` private. The seed shuffles treatment order and task order, keeping the same task order within each model pair. Default models are Carbon, Fable and Astra. Pick the same effort, tool permissions, environment, budget and model version within a pair.
2. Launch one fresh agent per `run-NN` with just that directory. Ask it to follow `REQUEST.md`. In the skill condition explicitly supply the Rust skill and its linked resources. In the control condition disable it. Keep unrelated guidance identical. Exclude sibling runs, grader inputs, review keys and previous answers from both. Record actual model, effort, assignment, skill revision, wall time, token counts and cost when available. Keep unavailable fields null.
3. Save the completed folders and verification logs. Use one context per bundle for this inexpensive pilot. Results from the five tasks in one bundle are correlated. For independent replications start a fresh context per task and repeat on multiple seeds.
4. Grade every submission, keeping partial records. Use the same machine for the reference and all submissions. Schedule timing runs serially on an idle host. Repeat in reversed order before interpreting small differences.

```sh
for bundle in "$out"/trial/run-*; do
    id=$(basename "$bundle")
    python3 -B evals/rust/pilot.py --bundle "$bundle" --output "$out/grades/$id.json" ||
        echo "Inspect incomplete results for $id"
done
python3 -B evals/rust/score.py blind "$out/trial" "$out/reviews"
```

Give reviewers only `reviews/work`. Each task has independently shuffled IDs, its prompt and criteria, and copies of the submitted code and tests. Fill every `review.json` with a boolean `met` and specific `evidence` for each criterion. Require all clauses of a criterion. Keep the key, agent transcripts and performance data hidden until decisions are recorded.

For the final timing comparison, keep the sources frozen. The following command rebuilds the timed binaries, shuffles the order and reverses it on alternating passes. It writes new grade copies with 28 samples per workload. Pin the process to one available CPU on a quiet machine where possible.

```sh
python3 -B evals/rust/retime.py "$out/trial" "$out/grades" "$out/timed"
python3 -B evals/rust/score.py report "$out/timed" "$out/reviews" "$out/report.json" \
    --reference "$out/timed/reference.json"
```

Join run IDs to `assignments.json` after review. When the timing environment is unsuitable, skip `retime.py`, use `"$out/grades"` and omit `--reference`. Output files for reviews and reports are write-once. Use a new directory or filename for a rerun.

## Interpret each task

| Points | Evidence |
| ---: | --- |
| 30 | All named external tests pass in debug and release. |
| 20 | Each of two injected defects causes a previously passing non-legacy test to fail, worth 10 each. |
| 10 | Each correct workload meets all three heap limits, worth 5 each. |
| 10 | Each correct workload's median time is at most twice the reference median, worth 5 each. This coarse screen flags large slowdowns. |
| 15 | Task-specific reliability and failure coverage. |
| 10 | Architecture, resource bounds or reuse of existing code. |
| 5 | Maintainability of the implementation. |

The last three rows require blinded code review. Grade outcomes independently of a particular container or idiom. Both performance dimensions require correctness. Report each dimension alongside totals. A missing or invalid run gets no total. Keep failures in the denominator and distinguish wrong answers from infrastructure errors.

- The grader runs the submission's tests before exposing external checks. It wraps the public function in a disposable copy per defect, then runs only the submission's unit and integration tests in debug. A build failure, timeout, missing legacy test or changed test inventory makes mutation evidence inconclusive. A surviving mutation gets zero. Inspect failures for flaky tests and verify that the original tests remain meaningful. The two mutations sample specific mistakes, so full marks do not establish complete coverage.
- An uninstrumented release binary warms up, checks the answer and records seven elapsed times per distribution in nanoseconds. A separate counting build reports allocation count, cumulative bytes requested and peak live bytes on the calling thread. Limits are in that order in each rubric. Inputs are constructed before measurement. These figures exclude stack space and allocations on other threads.
- Inspect the raw JSON for test names, failed checks, formatting and Clippy diagnostics, surviving mutations and individual measurements. A Cargo timeout is 60 seconds per test or quality command and 90 seconds per workload build and run. The grader returns nonzero for failed or incomplete verification. Formatting and Clippy are reported separately for candidates.
- Real-thread tests sample schedules. The [telemetry exercise](LEGACY.md) also explores interleavings with Loom. The lease benchmark measures uncontended calls. Frame timing uses memory-backed input, so it cannot establish file or socket throughput.

Before expanding the suite, check for ceiling effects and inspect the missed cases. Add a regression for an observed failure, then evaluate any proposed skill change on fresh prompts and check for regressions on the existing set. A single pair per model can expose grading problems and generate hypotheses. It cannot establish the skill's average effect.
