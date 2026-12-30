# Evaluate the Rust skill on the same task twice

This is a maintainer exercise. The installable skill lives under [skills/rust](../../skills/rust/SKILL.md). The [task](starter/TASK.md) asks an agent to improve an existing crate. Keep the [grading tests](contracts.rs), previous solutions and scoring notes outside both agents' working directories.

## Set up a pair

From the repository root, use stable Rust with Cargo, Clippy and rustfmt, plus Python 3.10 or newer. Prepare both copies from one dependency resolution.

```sh
pair=$(mktemp -d)
cp -R evals/rust/starter "$pair/a"
cargo generate-lockfile --manifest-path "$pair/a/Cargo.toml"
cp -R "$pair/a" "$pair/b"
python3 evals/rust/grade.py --check-starter
```

The last command expects the legacy test to pass and all six separate grading tests to fail on the untouched fixture. A compilation error, missing test or unexpected pass fails the check. CI runs this control without calling a model.

## Run the agents

Use two fresh contexts with the same model, reasoning effort, tools, Rust toolchain, limits and starting files. Give each only its assigned directory. Disable unrelated skills and inherited project instructions in both environments. Make the Rust skill unavailable to the control, including any globally installed copy. Give the treatment read access to the whole Rust skill directory. Randomize which directory receives the skill and reverse it on the next pair.

Use the same request in both contexts.

> Implement TASK.md in this crate. Keep changes local. Report decisions, verification and limitations.

For a test of the skill's **content**, explicitly instruct the treatment to use the supplied Rust skill. For a test of **automatic invocation**, enable discovery in the treatment and send the request unchanged. Record whether the skill was actually loaded. Keep the results of these two experiments separate. A skipped invocation gives information about discovery.

Retain the two patches, final responses and logs. Check that neither solution changed the manifest, lockfile, task, or existing test obligations. Run all generated code in a disposable environment without credentials. Grade only after both runs finish.

## Grade and inspect

```sh
cmp "$pair/a/Cargo.lock" "$pair/b/Cargo.lock"
python3 evals/rust/grade.py --solution "$pair/a" --timing
python3 evals/rust/grade.py --solution "$pair/b" --timing
```

The grader works in a fresh copy, runs each solution's tests with default features and with Loom, then adds the six held-out checks and runs them in release with the `model` feature. Blank or failed builds are incomplete runs. Record which checks failed. The ranking heap limit in this fixture is a regression check against copying the entire input. Inspect the algorithm separately to verify bounded growth. The optional timing run measures the same long ranking input five times, with 20 calls per sample. Alternate order on a quiet machine and keep the raw samples. Allocation instrumentation is present in both builds. Timing is advisory and never determines a pass.

Score each task twice, once for the automated check and once for the evidence in the patch and test log. Award one point per satisfied column per task. Review the patches without the assignment labels when possible.

| Task | Held-out check | Evidence to look for in the agent's work |
|---|---|---|
| Parse | Grammar, bounds, borrowed key and zero allocations | Tests reject malformed or overflowing values and protect borrowing or allocation behavior |
| Rank | Matches stable sorting with ties and requests at most 1 KiB of heap for 100,000 values | Bounded scratch space by inspection, independent correctness oracle and an optimized before/after measurement |
| Retry | Exact request counts on success, permanent failure and exhaustion | Production and tests share the retry loop. Tests inject waiting and assert the exact 10 and 20 ms delays without sleeping |
| Claim | Loom checks two callers and an already taken ticket | A failing interleaving was reproduced and a regression exercises the real claim operation |
| Storage | Inline common path, owner size on 64-bit and ordered growth | A test crosses the four-to-five boundary and the explanation accounts for spill and owner size |
| Reuse | Both prefixes, aliases and invalid paths | Both routes delegate to the existing mapping, with a regression covering the shared behavior |

For each pair record the skill revision, model, settings, invocation mode, actual activation, task outcomes, review evidence, elapsed time and limitations. Inspect failures before adding guidance. A single pair can reveal an ambiguous instruction or a weak check. Repeat on independent tasks and multiple fresh runs before claiming a general improvement.
