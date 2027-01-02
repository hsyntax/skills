"""Run from any directory with Python 3.10+ and stable Rust with rustfmt and Clippy."""

from collections import Counter
import os
import re
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
SKILL = ROOT / "skills/rust"
sys.path.insert(0, str(ROOT / "evals/rust"))
from process import cargo_env, update_stable

# Keep the core guide small. Move details into linked resources.
MAX_CHARS = 16_000
MAX_LINE = 500

# Only run these trusted templates, never shell text from Markdown. Start with
# both cargo new forms, then exercise the rest in the binary crate.
CREATE = {"cargo new NAME": "tour", "cargo new --lib NAME": "library"}
COMMANDS = (
    "cargo check -p PACKAGE --all-targets",
    "cargo test -p PACKAGE FILTER",
    "cargo test -p PACKAGE --test TARGET FILTER",
    "cargo test -p PACKAGE -- --list",
    "cargo doc --no-deps --document-private-items",
    "cargo build -p PACKAGE --timings",
    "cargo build --release -p PACKAGE --bin NAME",
    "cargo tree -d",
    "cargo tree --workspace -i PACKAGE",
    "cargo fmt --all -- --check",
    "cargo check --workspace --all-targets",
    "cargo clippy --workspace --all-targets -- -D warnings",
    "cargo test --workspace",
)


def check_guide(guide):
    longest = max(map(len, guide.splitlines()), default=0)
    if len(guide) > MAX_CHARS or longest > MAX_LINE:
        raise ValueError(f"SKILL.md has {len(guide)}/{MAX_CHARS} characters, "
                         f"longest line {longest}/{MAX_LINE}. Move details into a linked guide.")
    commands = set(re.findall(r"(?:^|`)(cargo [^`\n]+)", guide, re.M))
    expected = set(CREATE).union(COMMANDS)
    if commands != expected:
        raise ValueError(f"Update the Cargo smoke test for {commands ^ expected}")
    codes = set(re.findall(r"\bE[0-9]+\b", guide))
    if not re.search(r"`rustc --explain E[0-9]{4}`", guide):
        raise ValueError("Missing rustc --explain example")
    for code in sorted(codes):
        if len(code) != 5:
            raise ValueError(f"Expected four digits in Rust diagnostic code {code}")
        result = subprocess.run(["rustc", "--explain", code], capture_output=True)
        if result.returncode or not result.stdout.strip():
            raise ValueError(f"rustc could not explain {code}")


def check_commands(root):
    project = root / "tour"
    env = dict(cargo_env(root / "target"), CARGO_NET_OFFLINE="true")
    for template, name in CREATE.items():
        args = template.replace("NAME", name).split()
        subprocess.run([*args, "--vcs", "none"], cwd=root, env=env, check=True)
    (project / "tests").mkdir()
    (project / "tests/cli.rs").write_text("""\
#[test]
fn starts() {
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_tour"))
        .status()
        .unwrap();
    assert!(status.success());
}
""")
    names = {"NAME": project.name, "PACKAGE": project.name, "TARGET": "cli", "FILTER": "starts"}
    for template in COMMANDS:
        args = [names.get(word, word) for word in template.split()]
        result = subprocess.run(args, cwd=project, env=env, check=True,
                                stdout=subprocess.PIPE, text=True)
        if args[1] == "test":
            expected = "starts: test" if "--list" in args else "test starts ... ok"
            if expected not in result.stdout.splitlines():
                raise ValueError(f"{template} missed the integration test")


# Each group starts with a fresh Cargo project. Later chapters extend it.
# Destinations follow Rust and TOML fences in reading order, appending to repeats.
PROJECTS = [
    {"examples/stdlib": ["src/lib.rs", "tests/buffer.rs", "tests/fields.rs", "tests/reader.rs"]},
    {"examples/fast-defaults": ["Cargo.toml", "src/main.rs"]},
    {"examples/streaming": ["src/lib.rs"], "examples/file-cli": ["src/main.rs", "tests/cli.rs"]},
    {"examples/http": ["src/main.rs"]},
    {"examples/bounded-work": ["src/lib.rs"]},
    {
        "examples/scores": ["src/main.rs"],
        "examples/property-testing": ["src/main.rs"],
        "examples/failure-injection": ["src/main.rs"] * 2,
    },
    {"examples/deadline": ["src/lib.rs"]},
    {"examples/deterministic-simulation": ["src/lib.rs"]},
    {"examples/event-simulation": ["src/lib.rs"]},
    {"examples/shutdown": ["src/lib.rs"]},
    {"examples/store-contract": ["src/lib.rs"]},
    {"references/cargo": ["Cargo.toml", "src/lib.rs"]},
    {"examples/model-checking": ["src/lib.rs", "src/lib.rs"]},
    {
        "examples/inline-storage": ["src/lib.rs", "tests/storage.rs", "Cargo.toml", "benches/storage.rs"],
        "references/allocation-testing": ["examples/heap.rs"],
    },
    {"examples/fuzzing": ["src/lib.rs", "fuzz/src/main.rs"]},
]


# Keep the expected inventory independent of the code under test. Removing a
# test, marking it ignored or replacing it with another test must fail CI.
TESTS = {
    "std_patterns": [
        "append_commits_the_whole_batch_or_keeps_the_prefix",
        "scratch_uses_the_callers_allocator",
        "split_preserves_the_tail_and_empty_fields",
        "shared_reader_keeps_receive_exclusive",
    ],
    "ingest": [
        "tests::a_bad_line_writes_nothing",
        "tests::a_str_field_rejects_an_escape",
        "tests::borrows_plain_text_and_unescapes_the_rest",
        "tests::derived_types_accept_arrays_unless_told_otherwise",
        "tests::totals_merge_escaped_and_literal_keys",
    ],
    "frames": [
        "tests::handles_split_headers_empty_records_and_exact_capacity",
        "tests::rejects_truncation_and_oversize",
        "counts_records_and_rejects_a_truncated_tail",
        "missing_path_is_a_usage_error",
    ],
    "catalog": ["tests::routes_valid_missing_and_malformed_ids"],
    "batch": [
        "tests::limits_admission_and_drops_unfinished_work",
        "tests::processes_each_input_on_success",
    ],
    "scores": [
        "tests::breaks_ties_at_the_cutoff",
        "tests::handles_fewer_than_three_names",
        "tests::overflow_writes_nothing",
        "tests::rejects_a_missing_score",
        "tests::sums_before_ranking_and_breaks_ties_by_name",
        "properties::agrees_with_full_sort",
        "faults::failed_flush_reaches_the_caller",
        "faults::partial_output_is_not_repeated",
        "stalled_printer_leaves_the_next_label_untouched",
    ],
    "deadline": [
        "tests::deadline_drops_the_pending_operation",
        "tests::returns_the_result_before_the_deadline",
    ],
    "retries": [
        "tests::permanent_error_stops_immediately",
        "tests::stops_after_four_timeouts",
        "tests::succeeds_on_fourth_attempt",
    ],
    "delivery": ["tests::lost_reply_and_late_duplicate", "tests::replay_seeded_schedules"],
    "outbox": [
        "tests::overload_then_drain",
        "tests::failure_preserves_accepted_work",
        "tests::idle_shutdown",
    ],
    "queue": [
        "tests::identity_in_one_batch_and_after_commit",
        "tests::memory_contract",
        "tests::sqlite_contract",
        "tests::failed_enqueue_rolls_back_the_receipt",
        "tests::lost_reply_survives_reopen",
    ],
    "adapter": ["tests::rejects_zero"],
    "claims": ["deliveries::credits_are_idempotent", "interleavings::exactly_one_winner"],
    "labels": [
        "collapse_preserves_order_and_nonadjacent_repeats",
        "four_runs_stay_inline_and_five_spill",
        "two_labels_fit_the_record_budget",
    ],
    "runs": ["includes_the_final_run"],
}


def check_docs(docs):
    policy = (SKILL / "agents/openai.yaml").read_text()
    if not re.search(r"^policy:\n  allow_implicit_invocation: true$", policy, re.M):
        raise ValueError("Rust must support implicit invocation")
    if not re.match(r"---\nname: rust\ndescription: [^\n]+\n---\n", docs["SKILL"]):
        raise ValueError("Missing Rust skill metadata")
    check_guide(docs["SKILL"])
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


def example_env():
    return cargo_env(Path(os.environ["CARGO_TARGET_DIR"]))


def cargo(directory, *args):
    subprocess.run(["cargo", *args], cwd=directory, env=example_env(), check=True)


def check_tests(project, expected, *flags):
    result = subprocess.run(
        ["cargo", "test", *flags, "--", "--format", "pretty", "--color", "never"],
        cwd=project, env=example_env(), stdout=subprocess.PIPE, text=True,
    )
    print(result.stdout, flush=True)
    result.check_returncode()
    passed = Counter(re.findall(r"^test (\S+) \.\.\. ok$", result.stdout, re.M))
    wanted = Counter(expected)
    if passed != wanted:
        raise ValueError(f"{project.name} {flags}: missing {wanted - passed}, extra {passed - wanted}")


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
            if dest == "Cargo.toml" and "[dependencies]" in code:
                # The adapter replaces cargo new's empty dependency section.
                file.write_text(file.read_text().split("[dependencies]")[0] + code)
                continue
            mode = "a" if file in written or dest == "Cargo.toml" else "w"
            with file.open(mode) as out:
                out.write("\n" + code if mode == "a" else code)
            written.add(file)

    expected = TESTS[project.name]
    check_tests(project, expected)
    if "references/cargo" in chapters:
        cargo(project, "check", "--lib", "--no-default-features")
        check_tests(project, expected, "--no-default-features")
        check_tests(
            project, [*expected, "tests::decodes_json"],
            "--no-default-features", "--features", "json",
        )
    if "examples/fast-defaults" in chapters:
        # An unknown lint name is a warning, so a typo in the lint table fails here.
        cargo(project, "clippy", "--all-targets", "--", "-D", "warnings")
        cargo(project, "build", "--release")
    if "examples/inline-storage" in chapters:
        check_tests(project, expected, "--release", "--test", "storage")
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
    update_stable()
    os.environ["RUSTUP_TOOLCHAIN"] = "stable"
    docs = {
        p.relative_to(SKILL).with_suffix("").as_posix(): p.read_text()
        for p in SKILL.rglob("*.md")
    }
    check_docs(docs)
    with TemporaryDirectory() as tmp:
        check_commands(Path(tmp))
    # Share dependencies across the examples only. Remove artifacts on exit.
    with TemporaryDirectory() as tmp, TemporaryDirectory() as target:
        os.environ["CARGO_TARGET_DIR"] = target
        for project in PROJECTS:
            run_project(Path(tmp), project, docs)
        built = {p.name for p in Path(tmp).iterdir() if p.is_dir()}
        if built != TESTS.keys():
            raise ValueError(f"Project inventory mismatch: {built ^ TESTS.keys()}")
