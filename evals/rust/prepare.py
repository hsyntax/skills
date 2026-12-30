"""Prepare two clean copies per model. Keep the assignment file with the operator."""

import argparse
import json
from pathlib import Path
import random
import shutil

ROOT = Path(__file__).resolve().parent
REQUEST = """Handle the five independent maintenance requests in the order below.
In each directory, read prompt.md and update that crate. Preserve the public
API, existing tests, package files and toolchain. Keep work in src/lib.rs
and optional integration tests under tests/. Use the standard library.
Report changes and verification per directory. Work only in this bundle.
"""


def prepare(dest, models, seed):
    rnd = random.Random(seed)
    tasks = sorted((ROOT / "tasks").iterdir())
    dest.mkdir(parents=True, exist_ok=False)
    assignments = []
    for model in models:
        order = tasks.copy()
        rnd.shuffle(order)
        conditions = ["control", "skill"]
        rnd.shuffle(conditions)
        for condition in conditions:
            label = f"run-{len(assignments) + 1:02}"
            bundle = dest / label
            bundle.mkdir()
            for task in order:
                shutil.copytree(task / "starter", bundle / task.name,
                                ignore=shutil.ignore_patterns("target", ".git"))
                shutil.copyfile(task / "prompt.md", bundle / task.name / "prompt.md")
            names = [t.name for t in order]
            (bundle / "REQUEST.md").write_text(REQUEST + "\n" + "\n".join(names) + "\n")
            assignments.append(dict(run=label, model=model, condition=condition, order=names))
    (dest / "assignments.json").write_text(
        json.dumps({"seed": seed, "runs": assignments}, indent=2) + "\n"
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--models", nargs="+", default=["carbon", "fable", "astra"])
    parser.add_argument("--seed", type=int, required=True)
    args = parser.parse_args()
    prepare(args.destination, args.models, args.seed)
