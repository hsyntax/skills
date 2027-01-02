"""Repeat timing for frozen, graded sources in alternating orders on a quiet CPU."""

import argparse
from pathlib import Path
import random
import tempfile

from pilot import SHIPPED, fingerprint, materialize, require, setup_meter, suite_tasks
from process import run
import shipped
from score import read, write


def repeat_binaries(task, sources, results, tmp, rng):
    """Time each frozen release binary as a process, in the same alternating order."""
    binaries = {}
    for key, source in sources.items():
        row = results[key][task.name]
        if not row["valid"]:
            continue
        crate = source / task.name if source else task / "reference"
        require(row["source"] == fingerprint(crate), f"changed sources for {key}/{task.name}")
        materialize(task, crate, tmp / key)
        binaries[key] = shipped.build(tmp / key)
        for data in row["metrics"].values():
            data["ns"] = []
    (tmp / "inputs").mkdir()
    cases = next((list(results[k][task.name]["metrics"]) for k in binaries), [])
    workload = shipped.Workload(task, cases, tmp / "inputs")
    order = list(binaries)
    rng.shuffle(order)
    for _ in range(4):
        for key in order:
            for case, data in results[key][task.name]["metrics"].items():
                data["ns"].extend(workload.run(binaries[key], case)[0] for _ in range(7))
        order.reverse()


def repeat(task, sources, results, tmp, rng):
    if task.parent == SHIPPED:
        return repeat_binaries(task, sources, results, tmp, rng)
    binaries = {}
    for key, source in sources.items():
        row = results[key][task.name]
        if not row["valid"]:
            continue
        folder = tmp / key
        crate = source / task.name if source else task / "reference"
        require(row["source"] == fingerprint(crate), f"changed sources for {key}/{task.name}")
        setup_meter(crate, task, folder)
        build = run(["cargo", "build", "--release", "--locked"], folder, 90)
        require(build.returncode == 0, build.stdout)
        binaries[key] = folder / "target/release/subject"
        for data in row["metrics"].values():
            data["ns"] = []

    order = list(binaries)
    rng.shuffle(order)
    # Reverse the order in every second pass to balance early and late runs.
    for _ in range(4):
        for key in order:
            metrics = results[key][task.name]["metrics"]
            sample = run([str(binaries[key]), *metrics], tmp / key, 60)
            require(sample.returncode == 0, sample.stdout)
            for line in sample.stdout.splitlines():
                case, ns = line.split()
                metrics[case]["ns"].append(int(ns))
        order.reverse()
    for key in order:
        metrics = results[key][task.name]["metrics"]
        require(all(len(m["ns"]) == 28 for m in metrics.values()), "timing inventory changed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trial", type=Path)
    parser.add_argument("grades", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    plan = read(args.trial / "assignments.json")
    sources = {r["run"]: args.trial / r["run"] for r in plan["runs"]}
    sources["reference"] = None
    results = {k: read(args.grades / f"{k}.json") for k in sources}
    rng = random.Random(plan["seed"])
    for task in suite_tasks(plan.get("suite", "pilot")):
        print(task.name, flush=True)
        with tempfile.TemporaryDirectory() as tmp:
            repeat(task, sources, results, Path(tmp), rng)
    args.output.mkdir()
    for key, rows in results.items():
        write(args.output / f"{key}.json", rows)


if __name__ == "__main__":
    main()
