"""Check and measure tasks whose manifest, lockfile and release binary are part of the answer."""

import hashlib
import importlib.util
from pathlib import Path
import re
import shutil
import tempfile
import tomllib

from process import run

ROOT = Path(__file__).resolve().parent
TABLES = {"package", "profile", "lints", "dependencies", "dev-dependencies"}
DEPENDENCY = {"version", "features", "default-features", "package"}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def check_manifest(starter, text):
    """Allow registry dependencies, lints and non-dev profiles. Nothing that runs or redirects code."""
    manifest = tomllib.loads(text)
    require(manifest.keys() <= TABLES, f"unexpected manifest table {sorted(manifest.keys() - TABLES)}")
    require(manifest.get("package") == starter["package"], "changed package")
    require(manifest.get("profile", {}).get("dev") == starter["profile"]["dev"], "changed dev profile")
    for table in ("dependencies", "dev-dependencies"):
        for name, spec in manifest.get(table, {}).items():
            if isinstance(spec, str):
                continue
            require(isinstance(spec, dict) and "version" in spec and spec.keys() <= DEPENDENCY,
                    f"{name} must come from crates.io by version")


def check_input(task, source, fixed):
    require((source / fixed).read_bytes() == (task / "starter" / fixed).read_bytes(), f"changed {fixed}")
    starter = tomllib.loads((task / "starter/Cargo.toml").read_text())
    check_manifest(starter, (source / "Cargo.toml").read_text())
    require((source / "Cargo.lock").is_file(), "missing Cargo.lock")
    names = {p.name for p in (source / "src").iterdir()}
    require({"lib.rs", "main.rs"} <= names, "missing library or binary source")


def prebuild(project):
    """Dependencies can take longer than one test timeout. Build them once up front."""
    for flags, seconds in ([], 600), (["--release"], 900):
        job = run(["cargo", "test", "--locked", "--no-run", *flags], project, seconds)
        if job.returncode:
            return job.stdout[-1200:]
    return None


def choices(project):
    """Record what a reviewer needs to judge the dependency and build decisions."""
    manifest = tomllib.loads((project / "Cargo.toml").read_text())
    sources = {p.relative_to(project).as_posix(): p.read_text()
               for p in sorted((project / "src").rglob("*.rs"))}
    return {
        "dependencies": manifest.get("dependencies", {}),
        "dev_dependencies": manifest.get("dev-dependencies", {}),
        "release_profile": manifest.get("profile", {}).get("release", {}),
        "lints": manifest.get("lints", {}),
        "global_allocator": [name for name, text in sources.items() if "#[global_allocator]" in text],
        "unsafe": sum(len(re.findall(r"\bunsafe\b", text)) for text in sources.values()),
    }


def load_workload(task):
    spec = importlib.util.spec_from_file_location(f"workload_{task.name}", task / "workload.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(project):
    name = tomllib.loads((project / "Cargo.toml").read_text())["package"]["name"]
    job = run(["cargo", "build", "--locked", "--release", "--bin", name], project, 900)
    require(job.returncode == 0, "release build failed: " + job.stdout[-1200:])
    return project / "target/release" / name


class Workload:
    """Generated inputs, independently computed answers and the measuring runner for one task."""

    def __init__(self, task, cases, folder):
        module = load_workload(task)
        self.cases = {}
        for case in cases:
            args, data, expected = module.build(case)
            path = folder / f"{case}.in"
            path.write_bytes(data)
            self.cases[case] = (args, path, hashlib.sha256(expected).digest())
        self.folder = folder
        self.out = folder / "stdout"
        # Python's own peak memory would leak into a directly spawned child's figure.
        crate = folder / "runner"
        shutil.copytree(ROOT / "runner", crate, ignore=shutil.ignore_patterns("target"))
        job = run(["cargo", "build", "--locked", "--release"], crate, 300)
        require(job.returncode == 0, "runner build failed: " + job.stdout[-1200:])
        self.runner = crate / "target/release/runner"

    def run(self, binary, case):
        """Return wall nanoseconds and peak resident KiB for one correct run."""
        args, path, want = self.cases[case]
        job = run([str(self.runner), str(binary), str(path), str(self.out), *args], self.folder, 60)
        fields = job.stdout.split()
        require(job.returncode == 0 and len(fields) == 3, f"workload {case} did not run: {job.stdout[-400:]}")
        elapsed, peak, status = map(int, fields)
        require(status == 0 and hashlib.sha256(self.out.read_bytes()).digest() == want,
                f"workload {case} gave a wrong answer or failed")
        return elapsed, peak


def measure(project, task, spec):
    binary = build(project)
    rows = {}
    with tempfile.TemporaryDirectory() as tmp:
        workload = Workload(task, spec["cases"], Path(tmp))
        for case, limit in zip(spec["cases"], spec["rss_limits_kib"], strict=True):
            runs = [workload.run(binary, case) for _ in range(8)]
            # The first run warms the page cache and is not timed.
            peak = max(rss for _, rss in runs)
            rows[case] = {"ns": [ns for ns, _ in runs[1:]], "rss_kib": peak,
                          "within_budget": peak <= limit}
    return rows
