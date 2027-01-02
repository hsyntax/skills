"""Mask pilot sources for review and combine evidence with machine results."""

import argparse
import json
from pathlib import Path
import random
import shutil
from statistics import median
import tomllib

from pilot import SHIPPED, SUITES, check_input, fingerprint, require, suite_tasks

WEIGHTS = {"reliability": 15, "architecture": 10, "maintainability": 5}


def read(path):
    return json.loads(path.read_text())


def write(path, obj):
    with path.open("x") as f:
        json.dump(obj, f, indent=2)
        f.write("\n")


def verify_guidance(trial, plan):
    for assignment in plan["runs"]:
        if "guidance_sha256" in assignment:
            run = assignment["run"]
            root = trial / run / "guidance/rust"
            actual = fingerprint(root, (".",)) if root.exists() else None
            require(actual == assignment["guidance_sha256"], f"changed guidance for {run}")


def blind(trial, dest):
    plan = read(trial / "assignments.json")
    verify_guidance(trial, plan)
    runs = [r["run"] for r in plan["runs"]]
    dest.mkdir(parents=True)
    mapping = {r: {} for r in runs}
    for task in suite_tasks(plan.get("suite", "pilot")):
        rubric = tomllib.loads((task / "rubric.toml").read_text())
        evidence = rubric["evidence"]
        require(evidence.keys() == WEIGHTS.keys(), "incomplete rubric")
        folder = dest / "work" / task.name
        folder.mkdir(parents=True)
        shutil.copyfile(task / "prompt.md", folder / "prompt.md")
        write(folder / "criteria.json", evidence)
        random.SystemRandom().shuffle(runs)
        for i, run in enumerate(runs, 1):
            code = f"{i:02}"
            mapping[run][task.name] = code
            source = trial / run / task.name
            check_input(task, source)
            for name in ("src", "tests"):
                if (source / name).exists():
                    shutil.copytree(source / name, folder / code / name, copy_function=shutil.copyfile)
            if task.parent == SHIPPED:
                # Dependency and build choices are reviewed with the code.
                shutil.copyfile(source / "Cargo.toml", folder / code / "Cargo.toml")
            write(folder / code / "review.json",
                  {k: {"met": None, "evidence": ""} for k in WEIGHTS})
            if "owner" in rubric:
                write(folder / code / "reuse.json", {
                    "owner": rubric["owner"], "reused": None, "evidence": "",
                })
    write(dest / "key.json", mapping)


def score(row, review, reference):
    points = row["points"].copy()
    require(review.keys() == WEIGHTS.keys(), "missing review dimension")
    for name, value in WEIGHTS.items():
        entry = review[name]
        require(type(entry["met"]) is bool and entry["evidence"].strip(),
                f"missing decision or evidence for {name}")
        points[name] = value if entry["met"] else 0
    ratios = {}
    if not points["correctness"]:
        points["heap"] = points["speed"] = 0
    elif reference is not None and "metrics" in row:
        require(reference["valid"] and row["metrics"].keys() == reference["metrics"].keys(),
                "reference workload mismatch")
        for case, stats in row["metrics"].items():
            ratios[case] = median(stats["ns"]) / median(reference["metrics"][case]["ns"])
        # Shipped tasks set a tighter limit, because one build or dependency choice is the subject.
        points["speed"] = sum(5 for ratio in ratios.values() if ratio <= row.get("time_limit", 2))
    # Never silently inflate a partial run to a full score.
    total = sum(points.values()) if row["valid"] and "speed" in points else None
    return {"points": points, "relative_time": ratios, "total": total, "review": review}


def report(args):
    mapping = read(args.reviews / "key.json")
    reference = read(args.reference) if args.reference else None
    results = {}
    experiments = set()
    for run, tasks in mapping.items():
        raw = read(args.grades / f"{run}.json")
        require(raw.keys() == tasks.keys() and any(tasks.keys() == names for _, names in SUITES.values()),
                "task mismatch")
        if reference is not None:
            require(reference.keys() == tasks.keys(), "reference task mismatch")
        results[run] = {}
        for name, code in tasks.items():
            folder = args.reviews / "work" / name / code
            review = read(folder / "review.json")
            row = raw[name]
            if "points" in row:
                experiments.add((frozenset(tasks), row.get("mutation_set", "default")))
                require(len(experiments) == 1, "cannot compare different suites or mutation sets")
            if "source" in row:
                require(fingerprint(folder) == row["source"], f"changed review for {run}/{name}")
            results[run][name] = (score(row, review, reference[name] if reference else None)
                                  if "points" in row else {"error": row["error"], "total": None})
    write(args.output, results)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(required=True)
    mask = modes.add_parser("blind")
    mask.add_argument("trial", type=Path)
    mask.add_argument("reviews", type=Path)
    mask.set_defaults(action=lambda a: blind(a.trial, a.reviews))
    combine = modes.add_parser("report")
    combine.add_argument("grades", type=Path)
    combine.add_argument("reviews", type=Path)
    combine.add_argument("output", type=Path)
    combine.add_argument("--reference", type=Path)
    combine.set_defaults(action=report)
    args = parser.parse_args()
    args.action(args)
