"""Bound local Cargo jobs, including the test binary spawned by Cargo."""

import os
from pathlib import Path
import signal
import subprocess


def run(command: list[str], cwd: Path, timeout=300, env=None) -> subprocess.CompletedProcess[str]:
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
