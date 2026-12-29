"""Offline unit tests for scripts/rehearse_go_free.py (#92)."""

from __future__ import annotations

import json
import os
import shutil
import stat
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPTS_DIR = Path(__file__).resolve().parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import rehearse_go_free as rgf  # noqa: E402


def _create_fake_exe(directory: Path, stem: str) -> Path:
    if os.name == "nt":
        target = directory / f"{stem}.cmd"
        target.write_text("@echo off\r\necho fake\r\n", encoding="utf-8")
    else:
        target = directory / stem
        target.write_text("#!/bin/sh\necho fake\n", encoding="utf-8")
        target.chmod(target.stat().st_mode | stat.S_IXUSR)
    return target


class TestRehearseGoFree(unittest.TestCase):
    def test_build_go_free_env_strips_planted_go_and_keeps_other_tools(self) -> None:
        with tempfile.TemporaryDirectory(prefix="fart-gofree-path-") as td:
            root = Path(td)
            fake_go_dir = root / "custom-toolchain" / "bin"
            named_go_dir = root / "go" / "bin"
            keep_dir = root / "keep-tools"
            fake_go_dir.mkdir(parents=True)
            named_go_dir.mkdir(parents=True)
            keep_dir.mkdir(parents=True)

            _create_fake_exe(fake_go_dir, "go")
            _create_fake_exe(fake_go_dir, "gofmt")
            _create_fake_exe(keep_dir, "keepme")

            base_env = {
                "PATH": os.pathsep.join([str(fake_go_dir), str(named_go_dir), str(keep_dir)]),
                "FARTAPP_GO_ORACLE": "/tmp/fartapp",
                "GOROOT": "/usr/local/go",
                "GOPATH": "/tmp/gopath",
            }
            if os.name == "nt" and "PATHEXT" in os.environ:
                base_env["PATHEXT"] = os.environ["PATHEXT"]

            cleaned = rgf.build_go_free_env(base_env, cargo_target_dir="/tmp/target")
            self.assertNotIn("FARTAPP_GO_ORACLE", cleaned)
            self.assertNotIn("GOROOT", cleaned)
            self.assertNotIn("GOPATH", cleaned)
            self.assertEqual(cleaned["CARGO_TARGET_DIR"], "/tmp/target")
            self.assertIsNone(shutil.which("go", path=cleaned["PATH"]))
            self.assertIsNone(shutil.which("gofmt", path=cleaned["PATH"]))
            self.assertIsNotNone(shutil.which("keepme", path=cleaned["PATH"]))

    def test_audit_detects_planted_go_workflow_and_oracle_tests(self) -> None:
        with tempfile.TemporaryDirectory(prefix="fart-gofree-audit-") as td:
            repo = Path(td)
            (repo / ".github" / "workflows").mkdir(parents=True)
            (repo / ".github" / "workflows" / "ci.yml").write_text(
                "\n".join(
                    [
                        "name: CI",
                        "jobs:",
                        "  quality:",
                        "    steps:",
                        "      - name: Set up Go",
                        "        uses: actions/setup-go@0123456789abcdef0123456789abcdef01234567",
                        "      - name: Run oracle",
                        "        env:",
                        "          FARTAPP_GO_ORACLE: ./fartapp",
                        "        run: go test ./...",
                        "  pure_rust:",
                        "    steps:",
                        "      - name: Test Rust",
                        "        run: cargo test --locked --workspace",
                    ]
                )
                + "\n",
                encoding="utf-8",
            )
            (repo / "crates" / "fart-cli" / "tests").mkdir(parents=True)
            (repo / "crates" / "fart-cli" / "tests" / "parity.rs").write_text(
                "#[test]\nfn live_oracle_check() {\n    let _ = std::env::var_os(\"FARTAPP_GO_ORACLE\");\n}\n",
                encoding="utf-8",
            )
            (repo / "testdata" / "oracle").mkdir(parents=True)
            (repo / "testdata" / "oracle" / "snapshots.json").write_text(
                json.dumps(
                    {
                        "metadata": {
                            "schema": rgf.SNAPSHOT_SCHEMA,
                            "oracle_version": "test",
                            "recorded_from_commit": "abc1234",
                            "case_count": 1,
                        },
                        "json_cases": [{"id": "c1"}],
                        "text_cases": [],
                    }
                ),
                encoding="utf-8",
            )
            (repo / "go.mod").write_text("module example.com/test\n", encoding="utf-8")

            inv = rgf.audit_remaining_go_dependencies(repo)
            self.assertEqual(inv["go_sources_still_present"], ["go.mod"])
            self.assertEqual(inv["recorded_oracle_snapshots"]["case_count"], 1)
            self.assertEqual(
                [t["test_function"] for t in inv["rust_tests_gated_on_live_oracle"]],
                ["live_oracle_check"],
            )
            reasons = {item["reason"] for item in inv["workflow_steps_requiring_go"]}
            self.assertEqual(reasons, {"actions/setup-go", "FARTAPP_GO_ORACLE", "go command"})
            self.assertTrue(
                all(item["job"] == "quality" for item in inv["workflow_steps_requiring_go"])
            )

    def test_real_repository_audit_matches_expected_inventory(self) -> None:
        repo_root = SCRIPTS_DIR.parent
        inv = rgf.audit_remaining_go_dependencies(repo_root)
        self.assertGreaterEqual(inv["workflow_step_count"], 10)
        self.assertEqual(inv["recorded_oracle_snapshots"]["case_count"], 23)
        fn_names = {item["test_function"] for item in inv["rust_tests_gated_on_live_oracle"]}
        self.assertIn("go_oracle_parity_when_explicitly_enabled", fn_names)
        self.assertIn("recorded_oracle_snapshots_match_live_go_oracle_when_enabled", fn_names)
        self.assertIn("stage2_go_compat_commands_and_optional_go_oracle_parity", fn_names)

    def test_verify_repo_check_json_fails_closed(self) -> None:
        ok = rgf.verify_repo_check_json(
            json.dumps({"schema": rgf.REPOQUALITY_SCHEMA, "passed": True})
        )
        self.assertTrue(ok["passed"])
        with self.assertRaises(ValueError):
            rgf.verify_repo_check_json(
                json.dumps({"schema": rgf.REPOQUALITY_SCHEMA, "passed": False})
            )
        with self.assertRaises(ValueError):
            rgf.verify_repo_check_json(json.dumps({"schema": "wrong/v1", "passed": True}))


if __name__ == "__main__":
    unittest.main()
