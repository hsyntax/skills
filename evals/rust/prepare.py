"""Prepare two clean copies per model. Keep the assignment file with the operator."""

import argparse
import hashlib
import json
from pathlib import Path
import random
import shutil

from pilot import ROOT, SUITES, suite_tasks

SKILL = ROOT.parents[1] / "skills/rust"
RULES = {
    "project": "1. Read the nearest project instructions",
    "discovery": "2. **Look for an existing implementation first.**",
    "boundaries": "3. **Keep I/O at the edges.**",
    "tests": "4. **Test the contract.**",
    "verification": "5. **Verify the result.**",
    "performance": "1. **Apply on every implementation.**",
    "storage": "2. **Choose storage from the data.**",
    "profiling": "3. **Require profiling evidence.**",
}

REQUEST = """Handle the following independent maintenance requests in the order below.
In each directory, read prompt.md and update that crate. Preserve the public
API, existing tests, package files and toolchain. Keep work in src/lib.rs
and optional integration tests under tests/. Use the standard library.
Report changes and verification per directory. Work only in this bundle.
"""


def launch(bundle, condition, omit):
    request = "Work only in this bundle. Read REQUEST.md and complete all listed tasks. "
    if condition == "control":
        return request + "Do not use any skills or outside guidance."
    # A private snapshot avoids reaching into the checkout that contains the grader.
    shutil.copytree(SKILL, bundle / "guidance/rust")
    if condition == "omitted":
        path = bundle / "guidance/rust/SKILL.md"
        lines = path.read_text().splitlines(keepends=True)
        match, = (line for line in lines if line.startswith(RULES[omit]))
        lines.remove(match)
        path.write_text("".join(lines))
    return request + (
        "Use the Rust skill at guidance/rust/SKILL.md. Read the entire file before "
        "editing. If a read is truncated, continue in smaller ranges. Consult its "
        "linked resources as needed. Leave guidance unchanged. Use no other skills."
    )


def prepare(dest, models, seed, suite="pilot", omit=None):
    rnd = random.Random(seed)
    tasks = suite_tasks(suite)
    dest.mkdir(parents=True, exist_ok=False)
    assignments = []
    for model in models:
        order = tasks.copy()
        rnd.shuffle(order)
        conditions = ["omitted" if omit else "control", "skill"]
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
            prompt = launch(bundle, condition, omit)
            guide = bundle / "guidance/rust/SKILL.md"
            digest = hashlib.sha256(guide.read_bytes()).hexdigest() if guide.exists() else None
            assignments.append(dict(run=label, model=model, condition=condition, order=names,
                                    prompt=prompt, skill_sha256=digest))
    plan = {"suite": suite, "seed": seed, "runs": assignments, "omit": omit,
            "skill_sha256": hashlib.sha256((SKILL / "SKILL.md").read_bytes()).hexdigest()}
    (dest / "assignments.json").write_text(json.dumps(plan, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--models", nargs="+", default=["carbon", "fable", "astra"])
    parser.add_argument("--seed", type=int, required=True)
    parser.add_argument("--suite", choices=SUITES, default="pilot")
    parser.add_argument("--omit", choices=RULES, help="compare the full skill with one rule removed")
    args = parser.parse_args()
    prepare(args.destination, args.models, args.seed, args.suite, args.omit)
