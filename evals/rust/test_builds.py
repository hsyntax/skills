"""Keep stable toolchains and low-disk defaults consistent across disposable crates."""

import os
from pathlib import Path
import tempfile
import tomllib
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from pilot import ROOT, SUITES, suite_tasks
from process import cargo_env, run, update_stable


class Builds(unittest.TestCase):
    def test_starters(self):
        starters = [ROOT / "starter"]
        for suite in SUITES:
            starters.extend(task / "starter" for task in suite_tasks(suite))
        for starter in starters:
            with self.subTest(starter=starter):
                config = tomllib.loads((starter / "rust-toolchain.toml").read_text())
                self.assertEqual(config["toolchain"]["channel"], "stable")
                self.assertTrue({"rustfmt", "clippy"} <= set(config["toolchain"]["components"]))
                manifest = tomllib.loads((starter / "Cargo.toml").read_text())
                self.assertEqual(manifest["profile"], {"dev": {"incremental": False, "debug": 0}})

    def test_private_cargo_environment(self):
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder).resolve() / "target"
            parent = {"CARGO_TARGET_DIR": "/shared", "CARGO_INCREMENTAL": "1",
                      "CARGO_BUILD_PROFILE": "release"}
            env = cargo_env(target, parent)
            self.assertEqual(env["RUSTUP_TOOLCHAIN"], "stable")
            self.assertEqual(env["CARGO_TARGET_DIR"], str(target))
            self.assertEqual(env["CARGO_BUILD_BUILD_DIR"], str(target))
            self.assertEqual(env["CARGO_INCREMENTAL"], "0")
            self.assertEqual(env["CARGO_BUILD_PROFILE"], "dev")
            self.assertEqual(env["CARGO_PROFILE_DEV_DEBUG"], "0")
            self.assertEqual(parent["CARGO_TARGET_DIR"], "/shared")

    @patch.dict(os.environ, RUST_EVAL_MIN_FREE_MIB="100")
    @patch("process.shutil.disk_usage", return_value=SimpleNamespace(free=99 * 1024**2))
    def test_low_space_stops_before_build(self, usage):
        with patch("process.subprocess.Popen") as launch, self.assertRaisesRegex(OSError, "99 MiB"):
            run(["cargo", "test"], Path.cwd())
        launch.assert_not_called()

    @patch("process.subprocess.run")
    def test_refresh_before_online_trials_only(self, command):
        for offline in ("false", "true"):
            with patch.dict(os.environ, CARGO_NET_OFFLINE=offline):
                command.reset_mock()
                update_stable()
                calls = [args.args[0] for args in command.call_args_list]
                self.assertEqual(sum("install" in c for c in calls), int(offline == "false"))
                self.assertTrue(all("stable" in c for c in calls))
