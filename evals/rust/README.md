# Evaluating the Rust skill

Use the [hard suite](#stateful-tasks) for new comparisons and the original five-task pilot for continuity. Use the [shipped suite](#shipped-binaries) to test dependency, allocator and build choices. Use [activation probes](activation/README.md) to check whether a host selects it. The [telemetry exercise](LEGACY.md) separately tests compliance with an explicit specification, including Loom and inline storage.

The [first paired pilot](results/415/README.md) includes task scores, workload measurements and an analysis of where the rubric failed to distinguish solutions.

To measure how agents work, follow the [activity protocol](ACTIVITY.md) **before launching**. It compares discovery and reuse, repeated tool calls, compiler recovery, time to the first independently correct snapshot and tokens per solved task. It also supports removing one rule at a time. The [reference audit](ACTIVITY.md#plan-reference-checks-before-launch) compares what agents read before each edit with the specific test, memory or timing result for that task. These measurements stay separate from the 100-point score.

All evaluation material lives outside the installed skill. Keep the grading checkout away from agents solving tasks. Cargo executes submitted code, including tests. Run unfamiliar submissions inside disposable, credential-free workers with resource limits. The local timeout and temporary copies provide no sandbox.

## Verify the grader

Use 64-bit Linux, Python 3.11+ and rustup. Run from the repository root. The checker and trial preparation update stable Rust with rustfmt and Clippy, then print the compiler and Cargo versions. CI runs the same checker. Set `CARGO_NET_OFFLINE=true` only after installing stable and fetching the dependencies. Offline runs keep the installed stable toolchain.

Record the exact version before starting agents. Keep it fixed through grading and timing. Check `rustc -Vv` inside each starter or use `rustc +stable -Vv` outside one. The evals leave the machine's default toolchain alone.

```sh
python3 -B scripts/check-rust-skill.py
python3 -B -m unittest discover -s evals/rust
python3 -B evals/rust/activation/probe.py self-test
python3 -B evals/rust/grade.py --check-starter --timing
python3 -B evals/rust/grade.py --check-reference --timing
out=$(mktemp -d)
mkdir "$out/grades"
python3 -B evals/rust/pilot.py --controls --output "$out/grades/reference.json"
python3 -B evals/rust/regressions.py
python3 -B evals/rust/pilot.py --edge-mutations --controls --output "$out/edges.json"
python3 -B evals/rust/pilot.py --suite hard --controls --output "$out/hard.json"
python3 -B evals/rust/pilot.py --suite shipped --controls --output "$out/shipped.json"
```

These commands populate Cargo's cache. Use `CARGO_NET_OFFLINE=true` after that. CI runs these checks without agents. The pilot validates five failing starters, five working references, ten injected regressions, and two workloads per task. The starter must fail assertions in both profiles. The reference tests and independent contracts must each catch both defects. Reference formatting, Clippy, heap limits and workload answers must pass. CI has no speed threshold.

The [grader regression suite](regressions.py) also runs five deliberately damaged submissions. It checks for tests that miss both mutations, a missing legacy test, a release-only error, a changed lockfile and an uncompilable library. A fault in one task must preserve results for the other four.

[Observed regressions](observed.py) reconstruct mistakes from [415](results/415/README.md) and [416](results/416/README.md) on temporary reference copies. Four weakened test suites must each miss exactly one injected fault. These cover a full-width reservation, conflict precedence, a rejected replacement masked by eviction and a reversed transfer. The billing copy must also exceed the replay allocation budget. A fifth check proves a relay can report the right failure status while consuming an extra byte. Both independent and reference tests must catch it. Historical grades stay frozen.

The [skill checker](../../scripts/check-rust-skill.py) limits the core guide to 16,000 characters and 500 per line to keep details in linked guides. These are editorial limits in Unicode characters. It exercises the 15 documented Cargo commands on disposable projects, verifies the selected test actually runs, asks rustc to explain the diagnostic codes and checks the worked examples. For the [fast defaults](../../skills/rust/examples/fast-defaults.md) it also runs Clippy with warnings denied and a release build, so a misspelled lint or profile key fails CI. When changing a command, update the trusted smoke test alongside it.

| Task | What the user describes | What the operator measures |
| --- | --- | --- |
| [feed](tasks/feed/prompt.md) | Gateway wire format | Field grammar, integer bounds, borrowing and allocations |
| [frame-log](tasks/frame-log/prompt.md) | Incorrect totals on chunked reads | Interrupted reads, truncation, error identity and bounded storage |
| [lease](tasks/lease/prompt.md) | Overlapping dispatch reservations | Concurrent ownership, rejection near overflow, exhausted fast path |
| [reconcile](tasks/reconcile/prompt.md) | Retransmitted billing events | Mapping reuse, conflict order, overflow, memory under heavy replay |
| [window](tasks/window/prompt.md) | Slow dashboard query | Exhaustive small cases, tie handling, wide sums and linear work |

Each task has a `prompt.md`, a locked `starter/`, a `reference/src/lib.rs` overlay, independent `contracts.rs`, `workload.rs`, two `mutations/` and a `rubric.toml`. The five tasks use only the standard library. This isolates API and implementation decisions, and leaves dependency selection to separate exercises.

## Keep builds small

The starters set `debug = 0` and `incremental = false` in the dev profile. Tests inherit those settings. Debug assertions and overflow checks stay on. The harness selects dev by default even if local Cargo configuration sets another `build.profile`. Explicit `--release` and `--profile` still win.

- The checker shares dependencies in one temporary target directory for its example projects. Graders and checkpoint replay build each candidate in a private temporary directory. Build outputs are discarded on exit. The Cargo registry and installed toolchains persist.
- The harness checks the build volume before launching Cargo. Below 1,024 MiB free, free space or set `TMPDIR` to a larger volume. Set `RUST_EVAL_MIN_FREE_MIB` to change the reserve. This preflight cannot bound a running build or concurrent writers. Use a volume quota for a hard limit.
- Give each agent a fresh workspace with no shared Cargo target or build directory overrides. Keep only sources, tests and logs. Clean each finished crate's local build directory with `cargo clean --target-dir target` from that crate. Standalone agent commands run outside the harness's space check.

## Stateful tasks

Each hard task combines multiple rules that can interact across calls or events. Each has four mutations and two optimized workloads. All three use the same locked, standard-library setup as the pilot.

| Task | Independent checks | Workloads |
| --- | --- | --- |
| [cache](hard/cache/prompt.md) | Compare weighted LRU eviction, expiry, replacement and equal timestamps with a list model over 48 seeded traces and five budgets. | Many refreshes with few live keys, then frequent reads with occasional evictions. |
| [ledger](hard/ledger/prompt.md) | Recompute balances from a journal in wide arithmetic. Check each replay, alias, single-field change and direction swap within one batch and across commits. Verify conflict precedence and retry after rollback. | Small retries against a growing 16,384-receipt history and a 65,536-row delivery with 128 distinct receipts. |
| [relay](hard/relay/prompt.md) | Inject interrupted reads, backpressure, partial writes, blocked flushes and fatal errors. Check exact input position, bytes delivered and terminal behavior. | Short frames mixed with heartbeats and maximum-size frames sent to a slow sink. |

For every hard mutation CI requires the reference tests and independent contracts to detect the defect. A separate `weak.rs` integration test must pass both before and after injection. This checks that the fault can escape a plausible basic test. The grader also checks that four changes which preserve output violate heap budgets. They reserve a cache answer for every event, copy the receipt history, reserve for every replay or discard a reusable frame buffer.

The [calibration results](results/416/README.md) show which mistakes the tests caught on fresh solutions and on the frozen pilot submissions.

### Check for false positives and missed stalls

Hard grades use `mutation_set = "hard-v2"`. Regrade both sides together. The [replay of six saved submissions](results/444/replay.md) keeps the original scores intact.

- **Ledger** — The [direction mutation](hard/ledger/mutations/undirected.rs) copies the batch and builds a lookup table. A second run keeps those costs and disables the change to the transfer. Award credit only if at least one test fails with the fault and passes in the matched control. Inspect `mutations.undirected.result` and `mutations.undirected.control`. A test that fails both ways cannot establish which behavior it detected.
- **Relay** — The [read-ahead probe](hard/relay/read-ahead.rs) attempts a one-byte read on a blocked write. It saves the result on the stream and returns it on the next input request. A final-output check can still pass. Check `diagnostics.read-ahead` separately from the four scored mutations. The probe adds a field to a disposable copy of a named-field `Relay`. Unsupported declarations, incompatible initializers and build failures yield `inconclusive` without changing the score.

| Relay result | Interpretation |
| --- | --- |
| `killed` | A test failed after the early read was attempted. Inspect the failed assertion. A call counter can catch an attempt even when no byte moved. |
| `survived` | A byte was consumed early and all tests passed. |
| `not_exercised` | Tests passed but no byte was consumed early. Check `result.attempted` and `result.consumed`. Keep the next input ready while output is blocked. |
| `inconclusive` | The probe could not run reliably or the test inventory changed. |

## Shipped binaries

The pilot and hard tasks lock the manifest and use only the standard library, so they cannot tell a good dependency choice from a poor one. In the shipped suite the candidate owns `Cargo.toml`, `Cargo.lock` and a `src/main.rs`, and the grader times the release binary as a process. Use `--suite shipped` with the same [paired procedure](#run-a-paired-experiment).

| Task | What the user describes | Choice the workload exposes |
| --- | --- | --- |
| [decode](shipped/decode/prompt.md) | A dump summarizer killed for memory, with wrong minimums and silent truncation | Streaming with bounded memory, a checked record layout, a hasher for keys the program assigns |
| [routes](shipped/routes/prompt.md) | Workers queueing on a lock per lookup, reloads that merge and half apply | A published snapshot for read-mostly state, loaded once per batch |
| [tally](shipped/tally/prompt.md) | A log job that ignores its thread count, miscounts tags and drops bad lines | Borrowed decoding that survives escapes, a per-thread split, an allocator named in the binary |

Each task keeps the pilot layout: `prompt.md`, `starter/`, `reference/` (with its own manifest and lockfile), `contracts.rs`, two `mutations/` and a `rubric.toml`. `workload.py` replaces `workload.rs`. It builds the input for each case and computes the expected output in Python, independent of any Rust implementation.

- **What a candidate may change** — Registry dependencies by version, `[lints]` and any profile except `dev`. The package table, the toolchain file and the prompt stay fixed. Path, git and patched dependencies, build scripts and extra manifest tables are rejected before anything is built. Grading downloads the candidate's dependencies and runs their build scripts, so the [sandbox warning](#evaluating-the-rust-skill) matters more here.
- **Correctness and tests** — As in the pilot. The hidden tests also run the binary and check stdout, stderr and the exit status.
- **Time** — The grader builds with `cargo build --locked --release` and the candidate's own profile, then runs the binary eight times per case on a generated file and keeps the last seven. Scoring allows `time_limit = 1.25` times the reference median per case instead of 2. Run [`retime.py`](#review-and-compare) on a quiet host before reading a result near the limit.
- **Memory** — `rss_limits_kib` caps peak resident memory per case and takes the place of the heap counters. The limits sit well above the reference and catch only designs whose memory grows with the wrong quantity.
- **Choices** — Each grade records `choices`: dependencies, the release profile, lints, which file names a global allocator and how often `unsafe` appears. Reviewers get `Cargo.toml` with the sources and judge the choices under `architecture`.

The [runner](runner/src/main.rs) spawns each binary and reports its wall time and peak memory. A child inherits the memory high-water mark of the process that spawned it, so measuring from the Python driver would report Python's own peak.

The [first trial](results/445/README.md) ran this suite and the hard suite with and without the skill on Opus 5.6 High and Neon High.

### What the reference choices are worth

Medians of eight runs on one 8-core Linux host with Rust 1.101, four worker threads. Each row changes one thing in the reference.

| Task | Change | First case | Second case |
| --- | --- | ---: | ---: |
| decode | `std` hasher instead of `rustc-hash` | 1.90× | 1.43× |
| decode | Cargo's default release profile | 0.97× | 1.00× |
| routes | A mutex taken per lookup | 1.97× | 1.28× |
| routes | `std` hasher instead of `rustc-hash` | 1.10× | 1.12× |
| routes | Cargo's default release profile | 1.02× | 1.01× |
| tally | System allocator instead of `mimalloc` | 1.33× | 1.47× |
| tally | Owned strings instead of borrowed | 1.10× | 1.00× |
| tally | Cargo's default release profile | 1.05× | 1.02× |
| tally | All three together | 1.60× | 1.66× |

The 1.25 limit therefore separates the hasher in decode, the lock in routes and the allocator in tally. It cannot see the release profile on these workloads, and it cannot see the hasher in routes. The tally reference keeps `std`'s hasher because clients choose its keys. A faster unkeyed hasher there passes the time check, so the reviewer has to judge the exposure. No agent has run this suite yet. Check for ceiling effects before relying on it.

## Run a paired experiment

```sh
suite=hard  # use pilot for the original five tasks
out=$(mktemp -d)
mkdir "$out/grades"
python3 -B evals/rust/pilot.py --suite "$suite" --controls --output "$out/grades/reference.json"
python3 -B evals/rust/prepare.py "$out/trial" --suite "$suite" --seed 416
```

1. Keep `assignments.json` private. The seed shuffles treatment order and task order, keeping the same task order within each model pair. Default models are Carbon, Fable and Astra. Pick the same effort, tool permissions, environment, budget and model version within a pair.
2. Launch one fresh agent per `run-NN` with only that directory as its project. Send its exact `prompt` from the private assignment file. Preparation copies the skill and linked resources into `guidance/rust/` only in guided bundles. Keep it read-only. Disable host preloading of Rust in both conditions, including global skills and symlinks. Exclude siblings, grader inputs, review keys and previous answers. Keep all other guidance identical. Record model, effort, condition, skill revision, wall time, tokens and cost when available. Leave unavailable fields null.
3. Save the completed folders and verification logs. Use one context per bundle for this inexpensive pilot. Results from tasks in one bundle are correlated. For independent replications start a fresh context per task and repeat on multiple seeds.
4. Grade every submission, keeping partial records. Use the same machine for the reference and all submissions. Schedule timing runs serially on an idle host. Repeat in reversed order before interpreting small differences.

```sh
for bundle in "$out"/trial/run-*; do
    id=$(basename "$bundle")
    python3 -B evals/rust/pilot.py --suite "$suite" --bundle "$bundle" --output "$out/grades/$id.json" ||
        echo "Inspect incomplete results for $id"
done
python3 -B evals/rust/score.py blind "$out/trial" "$out/reviews"
```

### Verify skill exposure

Inspect the host's activity for each run before accepting a pair. Keep this record away from reviewers.

- For a guided run, verify a successful read of `guidance/rust/SKILL.md` before the first edit. Check the returned body against the snapshot. If the host clips long reads, request separate 30-line reads in both sessions and compare their combined output with the file. Each run's `skill_sha256` in the assignment file identifies that file. Record which linked resources the agent opened. A catalog entry, a launch instruction or the agent's statement alone cannot confirm a read.
- For a control, check the starting context and complete read history for preloaded Rust guidance or access to another copy. If the body was already supplied, discard the contaminated pair. If the record is missing or truncated, flag the uncertainty and rerun before using it for a strict comparison.
- Preserve the trace location, first read and first edit with each assignment. Explicit use measures what happens when the agent receives the skill. For automatic selection use the [activation protocol](activation/README.md) with an installed skill and no hint in the prompt.

### Review and compare

Give reviewers only `reviews/work`. Each task has independently shuffled IDs, its prompt and criteria, and copies of the submitted code and tests. Fill every `review.json` with a boolean `met` and specific `evidence` for each criterion. Require all clauses of a criterion. Keep the key, agent transcripts and performance data hidden until decisions are recorded.

For the final timing comparison, keep the sources frozen. The following command rebuilds the timed binaries, shuffles the order and reverses it on alternating passes. It writes new grade copies with 28 samples per workload. Pin the process to one available CPU on a quiet machine where possible.

```sh
python3 -B evals/rust/retime.py "$out/trial" "$out/grades" "$out/timed"
python3 -B evals/rust/score.py report "$out/timed" "$out/reviews" "$out/report.json" \
    --reference "$out/timed/reference.json"
```

Join run IDs to `assignments.json` after review. When the timing environment is unsuitable, skip `retime.py`, use `"$out/grades"` and omit `--reference`. Output files for reviews and reports are write-once. Use a new directory or filename for a rerun.

## Compare two versions of the skill

The [two-model trial](results/444/README.md) used Astra High and Neon High. Seed 444 gives both models the cache, relay and ledger order from the [routing trial](results/419/README.md) and the [earlier trial](results/418/README.md). It reverses the assignment order for the second model. To compare the current skill against the original, export the earlier skill from the repository root.

```sh
out=$(mktemp -d)
mkdir "$out/old" "$out/grades"
git archive c1fcd2f skills/rust | tar -x -C "$out/old"
python3 -B evals/rust/prepare.py "$out/trial" --suite hard --seed 444 --models astra neon \
    --original "$out/old/skills/rust"
```

Each model gets two bundles with the same task order and explicit skill prompt. The `original` bundle includes the earlier guide and all its supporting files. The `skill` bundle uses the current skill. Follow the [paired procedure](#run-a-paired-experiment) and verify delivery for both runs.

The assignment records both `skill_sha256` for the main file and `guidance_sha256` for the complete snapshot. The blind review step rejects a changed snapshot. A digest verifies file identity. Use the [exposure check](#verify-skill-exposure) to establish what the agent saw.

## Recheck saved pilot tests

Set `out` to a saved **pilot** experiment directory. Use `--edge-mutations` with the original pilot bundles to probe ten additional defects without asking agents to solve the problems again. This replaces the two mutations per task for that grading pass. The public prompts, contracts and workloads stay the same. Save results separately and compare the `source` fingerprints with the first run before attributing differences to the new faults.

```sh
mkdir "$out/edges"
for bundle in "$out"/trial/run-*; do
    id=$(basename "$bundle")
    python3 -B evals/rust/pilot.py --edge-mutations --bundle "$bundle" \
        --output "$out/edges/$id.json" || echo "Inspect incomplete results for $id"
done
```

## Interpret each task

| Points | Evidence |
| ---: | --- |
| 30 | All named external tests pass in debug and release. |
| 20 | Each detected defect earns 5 points on hard tasks or 10 on pilot tasks. Only a previously passing non-legacy test can earn credit. |
| 10 | Each correct workload meets all three heap limits, worth 5 each. |
| 10 | Each correct workload's median time is at most twice the reference median, worth 5 each. This coarse screen flags large slowdowns. |
| 15 | Task-specific reliability and failure coverage. |
| 10 | Architecture, resource bounds or reuse of existing code. |
| 5 | Maintainability of the implementation. |

The last three rows require blinded code review. Grade outcomes independently of a particular container or idiom. Both performance dimensions require correctness. Report each dimension alongside totals. A missing or invalid run gets no total. Keep failures in the denominator and distinguish wrong answers from infrastructure errors.

- The grader runs the submission's tests before exposing external checks. It wraps the public function in a disposable copy per defect, then runs only the submission's unit and integration tests in debug. A build failure, timeout, missing legacy test or changed test inventory makes mutation evidence inconclusive. A surviving mutation gets zero. Inspect failures for flaky tests and verify that the original tests remain meaningful. If only a resource assertion fails, repeat with the same wrapper overhead and the defect disabled. Report a [false positive](results/444/README.md#what-the-tests-distinguish) separately if the control fails too. The mutations sample specific mistakes, so full marks do not establish complete coverage.
- An uninstrumented release binary warms up, checks the answer and records seven elapsed times per distribution in nanoseconds. A separate counting build reports allocation count, cumulative bytes requested and peak live bytes on the calling thread. Limits are in that order in each rubric. Inputs are constructed before measurement. These figures exclude stack space and allocations on other threads.
- Inspect the raw JSON for test names, failed checks, formatting and Clippy diagnostics, surviving mutations and individual measurements. A Cargo timeout is 60 seconds per test or quality command and 90 seconds per workload build and run. The grader returns nonzero for failed or incomplete verification. Formatting and Clippy are reported separately for candidates.
- Real-thread tests sample schedules. The [telemetry exercise](LEGACY.md) also explores interleavings with Loom. The lease benchmark measures uncontended calls. Frame timing uses memory-backed input, so it cannot establish file or socket throughput.

Before expanding the suite, check for ceiling effects and inspect the missed cases. Add a regression for an observed failure, then evaluate any proposed skill change on fresh prompts and check for regressions on the existing set. A single pair per model can expose grading problems and generate hypotheses. It cannot establish the skill's average effect.
