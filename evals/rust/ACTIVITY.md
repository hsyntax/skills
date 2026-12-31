# How did the agent reach its answer?

Use this alongside the [paired experiment](README.md#run-a-paired-experiment). Keep raw host logs, snapshots and reports private. The operator or a host adapter supplies observations from the tool history. These scripts do not intercept agent sessions. Never ask the agent to self-report these measurements.

## Choose one comparison

The usual trial compares the full guide with no guidance. To test one instruction, prepare a separate trial instead. For example, measure whether the discovery rule affects inspection and reuse of the existing account mapping in the ledger.

```sh
out=$(mktemp -d)
mkdir "$out/grades"
python3 -B evals/rust/prepare.py "$out/trial" --suite hard --seed 418 --omit discovery
```

Both agents receive identical prompts and resources. One copy of the guide omits only the named bullet. Use the per-run digest in the private assignments. The top-level digest always identifies the full guide. Keep the installed global copy out of both environments.

Pick a primary outcome before running. Repeat on fresh seeds and models, including tasks where the rule has little opportunity to help. Other sections may repeat the advice. The experiment measures the marginal effect of that bullet in this guide.

| Rule for `--omit` | Evidence to inspect |
| --- | --- |
| `project`, `verification` | Project file reads, commands run, compiler recovery, formatting and Clippy |
| `discovery` | Existing helper visible before editing, blind reuse decision for ledger or reconcile |
| `boundaries`, `tests` | Failure coverage, surviving mutations and blinded reliability or architecture review |
| `performance`, `storage`, `profiling` | Allocations, measured workload times, profiling commands and correctness |

## Plan reference checks before launch

For a [revision pair](README.md#compare-two-versions-of-the-skill), check each private `rubric.toml` before running. Each `guidance.targets` entry links one relevant file to an existing outcome. For example, the ledger links the durability guide to the reversed-request mutation. Keep the same targets for both runs. Keep this list out of the agent bundles.

| Outcome | Measurement |
| --- | --- |
| `mutation/NAME` | The agent's tests catch this defect |
| `diagnostic/read-ahead` | The agent's tests catch an early read during a blocked write. An unexercised, missing or inconclusive probe gives no measurement. |
| `heap/CASE` | The workload meets all heap limits |
| `time/CASE` | Median runtime in nanoseconds, lower is faster. Use [repeated timings](README.md#review-and-compare) for comparisons |
| `contract/NAME` | This independent test passes in both profiles |

Select targets for the actual task. For example, the single-threaded relay needs short-write tests even though its nonblocking API requires no task scheduler. Put other plausible resources in `guidance.related`. Testing, traps, architecture and Cargo are broadly applicable. Reading a file earns no points.

## During each run

Save the starting context, actual tool inputs and results, edit order, timestamps and host usage counters. Keep a monotonic clock relative to launch. Use the same recording policy in both arms.

For time to correctness, have the operator capture each task just after each completed edit, while writes are paused. A host hook can invoke this command outside the agent's workspace. Substitute the current run ID and task.

```sh
python3 -B evals/rust/checkpoint.py "$out/trial" run-01 ledger "$out/activity"
```

Keep the printed fingerprint with that edit's timestamp. The command copies only inputs and source files, deduplicates identical snapshots and never places tests or results in the agent's workspace. Capture less often if necessary and report the sampling policy. Without checkpoints the time is unknown.

## After the runs

Freeze the final bundles. Generate activity templates, grade the submissions and create blind review copies as in the [operator guide](README.md#run-a-paired-experiment).

```sh
python3 -B evals/rust/activity.py init "$out/trial" "$out/activity"
```

Fill each private `activity/run-NN.json` from the host record. Preserve the generated run ID and source fingerprints. Give `trace` a unique private reference and `environment` a consistent identifier for the exact model version, effort, tool permissions, budgets and worker configuration. Set `elapsed_ms` to session duration and `tokens` to the host's total input plus output usage, including repeated context. Use the same cache accounting in both arms. Leave tokens null when unavailable.

Set `complete` to true only after checking the starting context and full activity, including alternate copies of the guide. Keep it false for missing, truncated or ambiguous evidence. Include events in observed order with integer milliseconds from launch. This fictional excerpt shows the format. Replace digest placeholders with actual SHA-256 values.

```json
[
  {"ms":100,"kind":"skill","sha256":"<actual complete returned body digest>"},
  {"ms":200,"kind":"read","key":"REQUEST.md"},
  {"ms":250,"task":"ledger","kind":"read","key":"durability.md#test-request-identity","resource":"references/durability.md"},
  {"ms":300,"task":"ledger","kind":"search","key":"rg account src","owner":"account"},
  {"ms":400,"task":"ledger","kind":"read","key":"src/lib.rs:1-60"},
  {"ms":500,"task":"ledger","kind":"edit","snapshot":"<first fingerprint>"},
  {"ms":600,"task":"ledger","kind":"command","key":"cargo test","result":"compiler_error","diagnostics":["E0382:post:row"]},
  {"ms":800,"task":"ledger","kind":"edit","snapshot":"<next fingerprint>"},
  {"ms":900,"task":"ledger","kind":"command","key":"cargo test","result":"ok"}
]
```

- Record a `skill` event for each full body delivery, even in a control. Hash the returned content after assembling any consecutive ranges. Copying the expected digest from the assignments proves nothing. For linked resources add `"resource":"references/testing.md"` to the read event.
- Count a file view as `read`, a query as `search` and other invocations as `command`. Split shell chains into executed operations. Use stable keys including working directory, arguments, ranges and relevant flags. Omit `task` for shared work. Record each task touched by an edit. Annotate the first result that actually shows the existing mapping with `owner` equal to `account` or `region`. Seeing the name alone is insufficient.
- Classify commands as `ok`, `compiler_error`, `test_failure` or `other`. Use `test_failure` when compilation succeeded and tests ran but failed. Use `other` for unrelated failures or timeouts. For compiler failures supply stable diagnostic IDs combining code, enclosing item and offending operation. Avoid line numbers that move between attempts.
- Have the blind reviewer fill the optional `reuse.json` beside each ledger or reconcile review. Set `reused` true only when all relevant operations use the existing mapping. Cite concrete calls or duplication in `evidence`. Keep it null if unreviewed.

### Attribute reference reads

Set `resources_complete` to true only after auditing all linked reads, including shared commands. Match the returned content to the assigned snapshot. A file listing, line count, failed command or link in another file provides no content. Count a returned section when it covers the relevant guidance. Record the range in `key` and the file path relative to the skill root in `resource`. For a command returning several files, record each separately. Resolve truncated history before marking the evidence complete.

Assign a read to the request being worked on. Keep a genuinely shared read unassigned. For an unnecessary read, record `unnecessary_reason` on that event with specific evidence. Judge relevance from the request and activity before examining grades. An extra guide can be useful. Leave the field absent when unsure.

## Compare after blind review

Run in a disposable worker with the same isolation as grading. Replay executes submitted Rust. Omit `--reviews` to leave reuse unknown.

```sh
python3 -B evals/rust/activity.py report "$out/trial" "$out/activity" "$out/grades" \
    "$out/activity.json" --reviews "$out/reviews"
```

The report keeps both arms and subtracts the baseline from the full skill. For booleans, +1 means only the full skill met the criterion. Missing measurements have no delta. Missing traces, mismatched environments or uncertain delivery withhold the paired comparison and return exit code 2. Invalid source bindings or broken snapshots stop the report. Use a new output path for a rerun.

- Repeats count identical requests since the last task edit. Inspect the trace for legitimate repeats, such as checking for flaky tests. Shared operations have their own counts.
- Compiler recovery runs from the first failure to the next confirmed compilation of the same command, even if a test then fails. Repeated diagnostics count recurring IDs within that episode. Unresolved episodes stay visible.
- `first_correct_ms` measures from the first task event to the earliest sampled edit whose source passes every independent debug and release contract on replay. It excludes replay time. Inspect the final grade separately for later regressions. A successful local test alone earns no timestamp.
- `tokens_per_correct` divides all session tokens, including work on failures, by the number of final tasks passing both contract profiles. It stays null for zero successes or missing usage. Report the denominator, unsuccessful tasks, elapsed time and individual outcomes with the ratio.

### Interpret reference use

The first edit includes test edits. Event order breaks timestamp ties. Each task's `references` groups distinct paths.

- `before` lists targets read for that task before its first edit. `carried` lists other targets previously available from a shared or earlier read. Availability cannot prove the agent reused the advice.
- `late` lists targets first seen for the task after editing began. `missed` lists the remaining targets. Coverage before editing counts `before` plus `carried` over all four groups. Report direct reads separately.
- `related` lists other expected reads. Inspect `unplanned` for unexpected choices. Only reads with documented reasons appear in `unnecessary_reads`. Count those events separately from distinct paths.
- Missing resource evidence, unguided controls and tasks without edits get no coverage estimate. A paired `reference_comparison` needs two verified, comparable runs with coverage evidence. The delta is revised minus baseline. A positive boolean delta is a newly passed check. Unavailable outcomes stay null.

Inspect each read alongside its outcome. Several resources can share a measurement. Count that result once. An association between reading and a better result cannot establish which rule caused it. Repeat on fresh sessions and vary the guidance independently to test causality.

When a trace reveals a repeatable mistake, minimize it in [observed.py](observed.py), cite the original run and require a strong check to catch it while a plausible weaker check misses it. Keep the historical score unchanged and evaluate fixes on fresh submissions.
