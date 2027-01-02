"""Prepare two clean copies per model. Keep the assignment file with the operator."""

import argparse
import hashlib
import json
from pathlib import Path
import random
import shutil

from pilot import ROOT, SUITES, fingerprint, suite_tasks
from process import update_stable

SKILL = ROOT.parents[1] / "skills/rust"
RULES = {
    "project": "- **Project**",
    "discovery": "- **Before coding**",
    "boundaries": "- **I/O at the edges**",
    "tests": "- **Tests**",
    "verification": "- **Finish gate**",
    "performance": "- **Default**",
    "storage": "- **Storage**",
    "profiling": "- **Measure first**",
    "defaults": "- **New code**",
}

REQUEST = """Handle the following independent maintenance requests in the order below.
In each directory, read prompt.md and update that crate. Preserve the public
API, existing tests, package files and toolchain. Keep work in src/lib.rs
and optional integration tests under tests/. Use the standard library.
Use each crate's own target/ for builds. After verification, remove its build
artifacts with cargo clean --target-dir target from that crate.
Report changes and verification per directory. Work only in this bundle.
"""

# The release binary, its dependencies and its build settings are part of the answer.
SHIPPED_REQUEST = """Handle the following independent maintenance requests in the order below.
In each directory, read prompt.md and update that crate. Preserve the public
API, existing tests, package name and toolchain. Keep sources under src/ and
optional integration tests under tests/. You may add crates.io dependencies,
lints and release build settings in Cargo.toml. Keep Cargo.lock up to date.
The release binary is what ships. Use each crate's own target/ for builds.
After verification, remove its build artifacts with cargo clean --target-dir
target from that crate. Report changes, the reason for each dependency or
build setting and verification per directory. Work only in this bundle.
"""


def launch(bundle, condition, omit, original):
    request = "Work only in this bundle. Read REQUEST.md and complete all listed tasks. "
    if condition == "control":
        return request + "Do not use any skills or outside guidance."
    # A private snapshot avoids reaching into the checkout that contains the grader.
    root = bundle / "guidance/rust"
    shutil.copytree(original if condition == "original" else SKILL, root)
    if condition == "omitted":
        path = root / "SKILL.md"
        lines = path.read_text().splitlines(keepends=True)
        match, = (line for line in lines if line.startswith(RULES[omit]))
        lines.remove(match)
        path.write_text("".join(lines))
    return request + (
        "Use the Rust skill at guidance/rust/SKILL.md. Read the entire file before "
        "editing. If a read is truncated, continue in smaller ranges. Consult its "
        "linked resources as needed. Leave guidance unchanged. Use no other skills."
    )


def prepare(dest, models, seed, suite="pilot", omit=None, original=None):
    if original is not None and (omit or not (original / "SKILL.md").is_file()):
        raise ValueError("supply a Rust skill directory and no omission for a revision trial")
    baseline = "omitted" if omit else "control"
    if original is not None:
        baseline = "original"
    rnd = random.Random(seed)
    tasks = suite_tasks(suite)
    dest.mkdir(parents=True, exist_ok=False)
    assignments = []
    for model in models:
        order = tasks.copy()
        rnd.shuffle(order)
        conditions = [baseline, "skill"]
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
            request = SHIPPED_REQUEST if suite == "shipped" else REQUEST
            (bundle / "REQUEST.md").write_text(request + "\n" + "\n".join(names) + "\n")
            prompt = launch(bundle, condition, omit, original)
            guide = bundle / "guidance/rust/SKILL.md"
            digest = hashlib.sha256(guide.read_bytes()).hexdigest() if guide.exists() else None
            assignments.append(dict(run=label, model=model, condition=condition, order=names,
                                    prompt=prompt, skill_sha256=digest,
                                    guidance_sha256=fingerprint(guide.parent, (".",)) if digest else None))
    plan = {"suite": suite, "seed": seed, "runs": assignments, "omit": omit,
            "skill_sha256": hashlib.sha256((SKILL / "SKILL.md").read_bytes()).hexdigest()}
    if original is not None:
        plan["original_guidance_sha256"] = fingerprint(original, (".",))
    (dest / "assignments.json").write_text(json.dumps(plan, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--models", nargs="+", default=["carbon", "fable", "astra"])
    parser.add_argument("--seed", type=int, required=True)
    parser.add_argument("--suite", choices=SUITES, default="pilot")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--original", type=Path,
                      help="compare an earlier Rust skill directory with the current skill")
    mode.add_argument("--omit", choices=RULES, help="compare the full skill with one rule removed")
    args = parser.parse_args()
    update_stable()
    prepare(args.destination, args.models, args.seed, args.suite, args.omit, args.original)
