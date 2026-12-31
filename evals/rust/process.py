"""Bound local Cargo jobs, including the test binary spawned by Cargo."""

import os
from pathlib import Path
import shutil
import signal
import subprocess


def update_stable():
    """Refresh once before a trial, never during grading of individual submissions."""
    if os.environ.get("CARGO_NET_OFFLINE", "").lower() not in ("true", "1"):
        subprocess.run(["rustup", "toolchain", "install", "stable", "--profile", "minimal",
                        "--component", "clippy,rustfmt", "--no-self-update"], check=True)
    subprocess.run(["rustup", "run", "stable", "rustc", "-Vv"], check=True)
    subprocess.run(["rustup", "run", "stable", "cargo", "-V"], check=True)


def cargo_env(target, env=None):
    """Keep Cargo artifacts inside the disposable build and leave disk headroom."""
    target = target.resolve()
    free = shutil.disk_usage(target.parent).free // (1024 * 1024)
    reserve = int(os.environ.get("RUST_EVAL_MIN_FREE_MIB", "1024"))
    if free < reserve:
        raise OSError(f"Rust eval stopped before build: {free} MiB free at {target.parent}, "
                      f"reserve {reserve} MiB. Free space or set TMPDIR to a larger volume.")
    # Cargo 1.101 can select release via build.profile even for a plain test.
    # Explicit --release and --profile flags still take precedence.
    return dict(os.environ if env is None else env, RUSTUP_TOOLCHAIN="stable",
                CARGO_BUILD_PROFILE="dev",
                CARGO_TARGET_DIR=str(target), CARGO_BUILD_BUILD_DIR=str(target),
                CARGO_INCREMENTAL="0", CARGO_PROFILE_DEV_DEBUG="0")


def run(command: list[str], cwd: Path, timeout=300, env=None) -> subprocess.CompletedProcess[str]:
    if command[0] == "cargo":
        env = cargo_env(cwd / "target", env)
    with subprocess.Popen(
        command, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        text=True, encoding="utf-8", errors="replace", start_new_session=True,
    ) as child:
        try:
            output, _ = child.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            output, _ = child.communicate()
            return subprocess.CompletedProcess(command, 124, output + f"\nTimeout after {timeout}s")
        return subprocess.CompletedProcess(command, child.returncode, output)
