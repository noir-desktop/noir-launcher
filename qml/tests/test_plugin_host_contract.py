"""Runner tests for shell/scripts/plugin-host.py (stdlib only)."""
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import tempfile
import unittest

HELPER = os.path.join(os.path.dirname(__file__), "..", "scripts", "plugin-host.py")
FIXTURES = os.path.join(os.path.dirname(__file__), "fixtures", "plugins")


def run_helper(*args, env=None, input_bytes=None, timeout=10):
    merged = dict(os.environ)
    if env:
        merged.update(env)
    proc = subprocess.run(
        ["python3", HELPER, *args],
        input=input_bytes,
        capture_output=True,
        timeout=timeout,
        env=merged,
    )
    return proc


class LauncherContractTest(unittest.TestCase):
    def test_query_and_activate(self):
        plugin = str(Path(FIXTURES) / "launcher-counter")
        query = run_helper("launcher-query", "--dir", plugin, "--query", "cl",
                           "--limit", "8", "--settings", '{"k":"v"}')
        self.assertEqual(query.returncode, 0, query.stderr)
        self.assertEqual(json.loads(query.stdout)["items"][0]["title"], "cl:8:v")
        for action, expected in [
            ("open", {"ok": True, "close": True}),
            ("delete", {"ok": True, "close": False}),
            ("fail", {"ok": False, "close": True, "message": "nope"}),
        ]:
            proc = run_helper("launcher-activate", "--dir", plugin, "--query", "cl",
                              "--item-id", "counter", "--action-id", action)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(json.loads(proc.stdout), expected)

    def test_query_that_looks_like_option(self):
        plugin = str(Path(FIXTURES) / "launcher-counter")
        proc = run_helper("launcher-query", "--dir", plugin, "--query", "--settings", "--limit", "8")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(json.loads(proc.stdout)["items"][0]["title"], "--settings:8:")

    def test_informational_item_without_actions(self):
        with tempfile.TemporaryDirectory() as tmp:
            plugin = Path(tmp) / "launcher-counter"
            shutil.copytree(Path(FIXTURES) / "launcher-counter", plugin)
            response = {"items": [{"id": "info", "title": "No results", "actions": []}]}
            (plugin / "run").write_text("#!/usr/bin/env python3\nprint(" + repr(json.dumps(response)) + ")\n")
            proc = run_helper("launcher-query", "--dir", str(plugin), "--query", "", "--limit", "8")
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(json.loads(proc.stdout), response)

    def test_invalid_responses(self):
        item = {"id": "x", "title": "Title", "actions": [{"id": "open", "label": "Open"}]}
        cases = [
            ({"items": [dict(item, id=str(i)) for i in range(51)]}, "too many items"),
            ({"items": [item, item]}, "duplicate item id"),
            ({"items": [dict(item, title=None)]}, "invalid item"),
            ({"items": [dict(item, id="x" * 129)]}, "invalid item"),
            ({"items": [dict(item, title="bad\n")]}, "invalid item"),
            ({"items": [dict(item, icon="unknown-icon")]}, "invalid item"),
            ({"items": {}}, "invalid response"),
            ({"items": [dict(item, actions=item["actions"] * 5)]}, "too many actions"),
        ]
        for flag in ("primary", "destructive"):
            cases.append(({"items": [dict(item, actions=[
                {"id": "open", "label": "Open", flag: True},
                {"id": "delete", "label": "Delete", flag: True},
            ])]}, "multiple " + flag + " actions"))
        with tempfile.TemporaryDirectory() as tmp:
            plugin = Path(tmp) / "launcher-counter"
            shutil.copytree(Path(FIXTURES) / "launcher-counter", plugin)
            for response, error in cases:
                with self.subTest(error=error):
                    (plugin / "run").write_text("#!/usr/bin/env python3\nprint(" + repr(json.dumps(response)) + ")\n")
                    proc = run_helper("launcher-query", "--dir", str(plugin), "--query", "", "--limit", "8")
                    self.assertEqual(proc.returncode, 1)
                    self.assertEqual(proc.stdout, b"")
                    self.assertEqual(proc.stderr.decode().strip(), "error: " + error)

    def test_invalid_requests(self):
        plugin = str(Path(FIXTURES) / "launcher-counter")
        for query, limit, error in [("x" * 201, "8", "invalid query"),
                                    ("", "0", "invalid limit"), ("", "51", "invalid limit")]:
            proc = run_helper("launcher-query", "--dir", plugin, "--query", query, "--limit", limit)
            self.assertEqual(proc.returncode, 1)
            self.assertEqual(proc.stderr.decode().strip(), "error: " + error)
        proc = run_helper("launcher-query", "--dir", str(Path(FIXTURES) / "counter"), "--query", "", "--limit", "8")
        self.assertEqual(proc.stderr.decode().strip(), "error: surface not enabled")
