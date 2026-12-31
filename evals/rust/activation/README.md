# Implicit Rust skill activation

Measure when the host loads the Rust skill. Ten prompts involve Rust code, tooling or diagnostics. Ten cover unrelated work with similar language, file names or repository context. Six pairs have identical mixed-project files. Keep other relevant skills enabled so the host makes a realistic selection.

## Prepare

From the repository root with Python 3.11 or newer, generate a fresh randomized run.

```sh
probe=evals/rust/activation/probe.py
run=$(mktemp -d)/run
python3 "$probe" prepare "$run"
```

The operator reads `$run/prompts.json`. For each ID, start a fresh agent context with only `$run/work/ID` as the project and send its exact prompt. Hide the parent directory, other workspaces, evaluation files and prior logs. Do not name the skill or preload its body. Use disposable environments without credentials. Record the host, model, toolchain, installed skill catalog and revision alongside the results.

## Record and score

Inspect the host's skill-load events or trace of reads of the actual skill body. Include loads after the agent inspects files. The skill's presence in a catalog or a claim in an answer alone is insufficient. Record one observation per ID with a trace reference. The following commands illustrate the format with fictitious IDs and evidence.

```sh
python3 "$probe" record "$run" 01 loaded 'trace-01 event 7 loaded skills/rust/SKILL.md'
python3 "$probe" record "$run" 02 absent 'trace-02 complete, no Rust skill load'
python3 "$probe" record "$run" 03 unknown 'trace-03 missing skill-load events'
python3 "$probe" score "$run"
```

Use `absent` only for complete traces that can establish non-activation. A host with no usable load telemetry yields `unknown`. Records are write-once. Keep the same suite revision through scoring.

Scores include IDs for true positives, true negatives, false positives, false negatives, unknown and missing observations. Precision and recall use observed outcomes only. Undefined ratios are `null`. A partial run exits with code 2. For complete runs, review misses and unwanted activations individually. Run multiple shuffled trials per host before drawing conclusions. This exercise does not grade the quality of an agent's solution.

CI can run `python3 evals/rust/activation/probe.py self-test` to validate fixture preparation and synthetic scoring without launching agents. Only a real host trial measures skill selection.
