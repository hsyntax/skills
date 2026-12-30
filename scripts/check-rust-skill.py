"""Run from any directory with Python 3.10+ and stable Cargo on PATH."""

import re
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

SKILL = Path(__file__).resolve().parents[1] / "skills/rust"

# Each group starts with a fresh Cargo project. Later chapters extend it.
# Destinations follow Rust and TOML fences in reading order, appending to repeats.
PROJECTS = [
    {"examples/streaming": ["src/lib.rs"], "examples/file-cli": ["src/main.rs", "tests/cli.rs"]},
    {"examples/http": ["src/main.rs"]},
    {"examples/bounded-work": ["src/lib.rs"]},
    {
        "examples/scores": ["src/main.rs"],
        "examples/property-testing": ["src/main.rs"],
        "examples/failure-injection": ["src/main.rs"],
    },
    {"examples/deadline": ["src/lib.rs"]},
    {"examples/deterministic-simulation": ["src/lib.rs"]},
    {"examples/model-checking": ["src/lib.rs", "src/lib.rs"]},
    {
        "examples/inline-storage": ["src/lib.rs", "tests/storage.rs", "Cargo.toml", "benches/storage.rs"],
        "references/allocation-testing": ["examples/heap.rs"],
    },
    {"examples/fuzzing": ["src/lib.rs", "fuzz/src/main.rs"]},
]


def check_docs(docs):
    if not re.match(r"---\nname: rust\ndescription: [^\n]+\n---\n", docs["SKILL"]):
        raise ValueError("Missing Rust skill metadata")
    covered = {name for project in PROJECTS for name in project}
    for name, doc in docs.items():
        path = SKILL / f"{name}.md"
        if (name.startswith("examples/") or "```rust" in doc) and name not in covered:
            raise ValueError(f"Add {name} to PROJECTS")
        if len(re.findall(r"^```", doc, re.M)) % 2:
            raise ValueError(f"Unclosed fence in {path}")
        for link in re.findall(r"\]\(([^)]+)\)", doc):
            if link.startswith(("https://", "http://")):
                continue
            file, _, anchor = link.partition("#")
            target = (path.parent / file).resolve() if file else path
            if not target.is_relative_to(SKILL) or not target.is_file():
                raise ValueError(f"Broken link in {path}: {link}")
            if anchor:
                headings = re.findall(r"^#+ (.+)$", target.read_text(), re.M)
                slugs = {re.sub(r"[^\w -]", "", h.lower()).replace(" ", "-") for h in headings}
                if anchor not in slugs:
                    raise ValueError(f"Broken anchor in {path}: {link}")


def cargo(directory, *args):
    subprocess.run(["cargo", *args], cwd=directory, check=True)


def run_project(root, chapters, docs):
    setup = docs[next(iter(chapters))]
    new = re.search(r"^cargo new (.*)$", setup, re.M)
    if not new:
        raise ValueError(f"Missing cargo new in {next(iter(chapters))}")
    args = new.group(1).split()
    cargo(root, "new", "--vcs", "none", *args)
    project = root / args[-1]
    written = set()
    for name, paths in chapters.items():
        print(f"Checking {name}", flush=True)
        doc = docs[name]
        # Only read dependency declarations. Never execute the shell snippets.
        for deps in re.findall(r"(?:^|`)cargo add ([^`\n]+)", doc, re.M):
            cargo(project, "add", *deps.split())
        blocks = re.findall(r"^```(?:rust|toml)\n(.*?)^```$", doc, re.M | re.S)
        for dest, code in zip(paths, blocks, strict=True):
            file = project / dest
            file.parent.mkdir(parents=True, exist_ok=True)
            mode = "a" if file in written or dest == "Cargo.toml" else "w"
            with file.open(mode) as out:
                out.write("\n" + code if mode == "a" else code)
            written.add(file)

    cargo(project, "test")
    if "examples/inline-storage" in chapters:
        cargo(project, "test", "--release", "--test", "storage")
        cargo(project, "test", "--bench", "storage")
        cargo(project, "run", "--example", "heap")
    if "examples/fuzzing" in chapters:
        # Smoke-test the actual target with a seed on stable, without coverage instrumentation.
        fuzz = project / "fuzz"
        (fuzz / "Cargo.toml").write_text(
            '[package]\nname = "smoke"\nversion = "0.0.0"\nedition = "2024"\n'
            '[dependencies]\nruns = { path = ".." }\nlibfuzzer-sys = "0.4"\n'
        )
        (fuzz / "trailing").write_bytes(b"abbccc")
        cargo(fuzz, "run", "--", "trailing")


if __name__ == "__main__":
    docs = {
        p.relative_to(SKILL).with_suffix("").as_posix(): p.read_text()
        for p in SKILL.rglob("*.md")
    }
    check_docs(docs)
    with TemporaryDirectory() as tmp:
        for project in PROJECTS:
            run_project(Path(tmp), project, docs)
