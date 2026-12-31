"""Compare private host activity with independent Rust outcomes after blind review."""

import argparse
from collections import Counter
from pathlib import Path
import re
from statistics import median
import tomllib

from checkpoint import verify
from pilot import complete, fingerprint, require, suite_tasks
from score import read, verify_guidance, write


def natural(value):
    return type(value) is int and value >= 0


def label(value):
    return isinstance(value, str) and bool(value.strip())


def templates(trial, dest):
    """Freeze source identities before annotating the host logs."""
    require(not dest.resolve().is_relative_to(trial.resolve()), "keep logs outside trial")
    dest.mkdir(parents=True, exist_ok=True)  # Checkpoints may already exist.
    for run in read(trial / "assignments.json")["runs"]:
        key = run["run"]
        write(dest / f"{key}.json", {
            "run": key, "trace": "", "complete": False, "environment": "",
            "elapsed_ms": None, "tokens": None, "resources_complete": False, "events": [],
            "sources": {name: fingerprint(trial / key / name) for name in run["order"]},
        })


def audit(run, trace):
    """A catalog entry or partial read cannot establish delivery."""
    require(trace["run"] == run["run"] and type(trace["complete"]) is bool, "wrong trace")
    if not trace["complete"]:
        return "incomplete"
    require(label(trace["trace"]) and label(trace["environment"]), "missing host evidence")
    require(natural(trace["elapsed_ms"]) and
            (trace["tokens"] is None or natural(trace["tokens"])), "invalid usage")
    if not trace["events"]:
        return "empty trace"
    last = 0
    edited = False
    delivered = False
    expected = run["skill_sha256"]
    for event in trace["events"]:
        require(natural(event["ms"]) and last <= event["ms"] <= trace["elapsed_ms"],
                "events must be ordered within the run")
        last = event["ms"]
        if "resource" in event:
            require(event["kind"] == "read" and label(event["resource"]), "invalid resource read")
        if "unnecessary_reason" in event:
            require("resource" in event and label(event["unnecessary_reason"]),
                    "unnecessary reads need a resource and reason")
        if event["kind"] == "skill":
            require("task" not in event, "skill reads belong to the whole run")
            if not expected or event.get("sha256") != expected:
                return "unexpected guidance"
            delivered |= not edited
        else:
            require(event.get("task") in run["order"] or
                    ("task" not in event and event["kind"] in ("search", "read", "command")),
                    "unexpected task")
            if not expected and event.get("resource"):
                return "unexpected guidance"
            edited |= event["kind"] == "edit"
    if expected and not delivered:
        return "missing or late guidance"
    return "verified"


def activity(events, owner):
    counts = Counter()
    seen = set()
    pending = {}
    recoveries = []
    first_edit = discovery = None
    for event in events:
        kind, ms = event["kind"], event["ms"]
        if kind == "edit":
            if first_edit is None:
                first_edit = ms
            seen.clear()
            continue
        require("snapshot" not in event, "only edits can carry checkpoints")
        require(kind in ("search", "read", "command") and label(event["key"]), "invalid tool")
        key = event["key"]
        counts[kind] += 1
        if (kind, key) in seen:
            counts[f"repeat_{kind}"] += 1
        seen.add((kind, key))
        if "owner" in event:
            require(owner and event["owner"] == owner and kind in ("read", "search"),
                    "unexpected owner")
            if discovery is None:
                discovery = first_edit is None
        if kind != "command":
            require("result" not in event, "unexpected result")
            continue
        result = event.get("result")
        require(result in ("ok", "compiler_error", "test_failure", "other"),
                "invalid command result")
        if result == "compiler_error":
            counts["compiler_failures"] += 1
            _, diagnostics = pending.setdefault(key, (ms, set()))
            ids = event["diagnostics"]
            require(isinstance(ids, list) and ids and all(map(label, ids)), "missing diagnostics")
            counts["repeated_diagnostics"] += len(diagnostics.intersection(ids))
            diagnostics.update(ids)
        elif result in ("ok", "test_failure") and key in pending:
            start, _ = pending.pop(key)
            recoveries.append(ms - start)
    return {
        **{k: counts[k] for k in ("read", "search", "command", "repeat_read", "repeat_search",
                                  "repeat_command", "compiler_failures", "repeated_diagnostics")},
        "unresolved": len(pending), "recovery_ms": recoveries,
        "median_recovery_ms": median(recoveries) if recoveries else None,
        "time_to_edit_ms": first_edit - events[0]["ms"] if first_edit is not None else None,
        "owner_seen_before_edit": bool(discovery) if owner and first_edit is not None else None,
    }


# These guides can help with any of the maintenance tasks.
GENERAL = {"references/testing.md", "references/traps.md", "references/architecture.md",
           "references/cargo.md"}


def reference_usage(events, name, guidance):
    """Use event order, including when a read and an edit share a timestamp."""
    cut = next((i for i, e in enumerate(events)
                if e.get("task") == name and e["kind"] == "edit"), None)
    if cut is None:
        return None
    early = {e["resource"] for e in events[:cut] if "resource" in e}
    direct = {e["resource"] for e in events[:cut] if e.get("task") == name and "resource" in e}
    opened = {e["resource"] for e in events if e.get("task") == name and "resource" in e}
    targets = set(guidance["targets"])
    related = GENERAL.union(guidance["related"])
    return {
        "before": sorted(targets & direct),
        "carried": sorted(targets & (early - direct)),
        "late": sorted((targets & opened) - early),
        "missed": sorted(targets - early - opened),
        "related": sorted(opened & related),
        "unplanned": sorted(opened - targets - related),
    }


def observed_outcome(grade, metric):
    kind, key = metric.split("/")
    if not grade["valid"]:
        return None
    if kind in ("mutation", "diagnostic"):
        status = grade.get(kind + "s", {}).get(key, {}).get("status")
        return status == "killed" if status in ("killed", "survived") else None
    if kind == "contract":
        results = [grade["contracts"][p]["tests"].get(key) for p in ("debug", "release")]
        return all(r == "ok" for r in results) if all(r in ("ok", "FAILED") for r in results) else None
    require(kind in ("heap", "time"), "invalid reference outcome")
    row = grade["metrics"].get(key)
    if row is None:
        return None
    return row["within_budget"] if kind == "heap" else median(row["ns"])


def compare_references(base, full):
    """Keep the direction of a change separate from any claim about its cause."""
    if not base["references"] or not full["references"]:
        return None

    def exposure(row, path):
        return next(k for k in ("before", "carried", "late", "missed")
                    if path in row["references"][k])

    result = {}
    for path, metric in full["targets"].items():
        a, b = base["outcomes"][metric], full["outcomes"][metric]
        result[path] = {
            "baseline": exposure(base, path), "skill": exposure(full, path),
            "metric": metric, "baseline_value": a, "skill_value": b,
            "delta": b - a if a is not None and b is not None else None,
        }
    return result


def reuse(reviews, run, task, owner, source):
    if not reviews or not owner:
        return None
    code = read(reviews / "key.json")[run][task]
    folder = reviews / "work" / task / code
    require(fingerprint(folder) == source, "changed reviewed source")
    decision = read(folder / "reuse.json")
    if decision["reused"] is None:
        return None
    require(decision["owner"] == owner and type(decision["reused"]) is bool
            and label(decision["evidence"]), "invalid reuse review")
    return decision["reused"]


def checkpoints(task, events, directory):
    results = {}
    first = None
    for event in events:
        if "snapshot" not in event:
            continue
        digest = event["snapshot"]
        require(event["kind"] == "edit" and re.fullmatch("[0-9a-f]{64}", digest),
                "invalid checkpoint")
        if digest not in results:
            results[digest] = verify(task, directory / digest, digest)
        if results[digest] and first is None:
            first = event["ms"] - events[0]["ms"]
    return {"first_correct_ms": first, "checkpoints": results}


def summarize(run, trace, tasks, grades, directory, reviews):
    status = audit(run, trace)
    result = {"status": status, "condition": run["condition"], "run": run["run"],
              "trace": trace.get("trace")}
    if status != "verified":
        return result
    result["skill_sha256"] = run["skill_sha256"]
    require(grades.keys() == trace["sources"].keys() == tasks.keys(), "task mismatch")
    shared = [e for e in trace["events"] if "task" not in e and e["kind"] != "skill"]
    result["shared"] = activity(shared, None)
    result["resources"] = [e["resource"] for e in trace["events"] if "resource" in e]
    measured = bool(run["skill_sha256"]) and trace.get("resources_complete") is True
    result["unnecessary_reads"] = [
        {"task": e.get("task"), "resource": e["resource"], "reason": e["unnecessary_reason"]}
        for e in trace["events"] if "unnecessary_reason" in e
    ] if measured else None
    rows = {}
    for name, task in tasks.items():
        grade = grades[name]
        digest = trace["sources"][name]
        if "error" in grade:
            return dict(result, status=f"grading error for {name}", error=grade["error"])
        require(grade["source"] == digest, f"unbound grade for {name}")
        rubric = tomllib.loads((task / "rubric.toml").read_text())
        owner = rubric.get("owner")
        events = [e for e in trace["events"] if e.get("task") == name]
        if digest != fingerprint(task / "starter") and not any(e["kind"] == "edit" for e in events):
            return dict(result, status=f"missing edit for {name}")
        correct = all(complete(grade["contracts"][p], rubric["contracts"])
                      for p in ("debug", "release"))
        guidance = rubric["guidance"]
        targets = guidance["targets"]
        rows[name] = {
            "references": reference_usage(trace["events"], name, guidance) if measured else None,
            "targets": targets,
            "outcomes": {metric: observed_outcome(grade, metric) for metric in sorted(set(targets.values()))},
            **activity(events, owner), **checkpoints(task, events, directory / name),
            "reused": reuse(reviews, run["run"], name, owner, digest),
            "correct": correct, "valid": grade["valid"], "source": digest,
            "tests": grade["points"]["tests"] if grade["valid"] else None,
            "heap": grade["points"]["heap"] if correct and "metrics" in grade else None,
            "quality": all(grade["quality"][k]["exit"] == 0 for k in ("fmt", "clippy")),
        }
    solved = sum(row["correct"] for row in rows.values())
    tokens = trace["tokens"]
    per_correct = tokens / solved if solved and tokens is not None else None
    return dict(result, tasks=rows, correct_tasks=solved, elapsed_ms=trace["elapsed_ms"],
                tokens=tokens, tokens_per_correct=per_correct,
                environment=trace["environment"])


def difference(a, b):
    return {key: value - b[key] for key, value in a.items()
            if isinstance(value, (int, float)) and isinstance(b[key], (int, float))}


def compare(trial, logs, grades, reviews=None):
    plan = read(trial / "assignments.json")
    verify_guidance(trial, plan)
    tasks = {task.name: task for task in suite_tasks(plan["suite"])}
    pairs = []
    runs = plan["runs"]
    require(runs and len({run["run"] for run in runs}) == len(runs), "invalid runs")
    baseline = "omitted" if plan.get("omit") else "control"
    if plan.get("original_guidance_sha256"):
        baseline = "original"
    for a, b in zip(runs[::2], runs[1::2], strict=True):
        require(a["model"] == b["model"] and a["order"] == b["order"] and
                {a["condition"], b["condition"]} == {baseline, "skill"}, "invalid pair")
        pair = {"model": a["model"], "delta": None}
        pairs.append(pair)
        mutations = set()
        for run in (a, b):
            key = run["run"]
            if run["condition"] == "skill":
                require(run["skill_sha256"] == plan["skill_sha256"], "wrong full skill")
            elif baseline == "original":
                require(run["skill_sha256"] and run["guidance_sha256"] == plan["original_guidance_sha256"],
                        "wrong original skill")
            elif baseline == "omitted":
                require(run["skill_sha256"] and run["skill_sha256"] != plan["skill_sha256"],
                        "unchanged guide in omission trial")
            else:
                require(run["skill_sha256"] is None, "control unexpectedly has guidance")
            path = logs / f"{key}.json"
            record = {"run": key, "status": "missing trace"}
            if path.exists() and not (grades / path.name).exists():
                record["status"] = "missing grades"
            elif path.exists():
                raw = read(grades / f"{key}.json")
                mutations.update(r.get("mutation_set", "default") for r in raw.values())
                record = summarize(run, read(path), tasks, raw, logs / key, reviews)
                if record["status"] == "verified":
                    guide = trial / key / "guidance/rust"
                    known = {p.relative_to(guide).as_posix() for sub in ("references", "examples")
                             for p in (guide / sub).glob("*.md")}
                    require(set(record["resources"]) <= known, "unknown resource in trace")
            pair[run["condition"]] = record
        full, base = pair["skill"], pair[baseline]
        if full["status"] == base["status"] == "verified":
            require(len(mutations) == 1, "mixed mutation sets")
            pair["mutation_set"] = mutations.pop()
            if full["environment"] != base["environment"]:
                pair["reason"] = "environment mismatch"
            elif full["trace"] == base["trace"]:
                pair["reason"] = "same trace"
            else:
                pair["reference_comparison"] = {
                    name: compare_references(base["tasks"][name], full["tasks"][name])
                    for name in tasks
                }
                pair["delta"] = {
                    **difference(full, base),
                    "shared": difference(full["shared"], base["shared"]),
                    "tasks": {name: difference(full["tasks"][name], base["tasks"][name])
                              for name in tasks},
                }
    return {"suite": plan["suite"], "seed": plan["seed"], "omit": plan.get("omit"),
            "skill_sha256": plan["skill_sha256"], "pairs": pairs}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest="mode", required=True)
    init = modes.add_parser("init")
    report = modes.add_parser("report")
    for command in (init, report):
        command.add_argument("trial", type=Path)
        command.add_argument("logs", type=Path)
    report.add_argument("grades", type=Path)
    report.add_argument("output", type=Path)
    report.add_argument("--reviews", type=Path)
    args = parser.parse_args()
    if args.mode == "init":
        templates(args.trial, args.logs)
    else:
        data = compare(args.trial, args.logs, args.grades, args.reviews)
        write(args.output, data)
        if any(pair["delta"] is None for pair in data["pairs"]):
            raise SystemExit(2)
