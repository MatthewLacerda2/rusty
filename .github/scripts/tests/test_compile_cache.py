#!/usr/bin/env python3
"""The shared compile cache's trust boundary, held mechanically.

Whoever can write the R2 bucket can plant a compiled crate that every later build
trusts, and a build runs arbitrary code (build scripts, proc-macros). So the write
key may be read by exactly one job: `compile-cache.yml`'s `fill`, on a push to
`main`, in the `compile-cache-write` environment whose deployment branches are
`main` alone. Everything else, pull-request and merge-queue runs included, holds the
read-only key. A repository secret would not be enough: a `pull_request` run of any
branch pushed to this repository can read one.
"""

from __future__ import annotations

import re
import subprocess
import unittest
from pathlib import Path

from tests.workflows import WORKFLOW_DIR, jobs, read

GITHUB = Path(__file__).resolve().parents[2]
WRITER = "compile-cache.yml"
#: The write key's two secrets (the read key's are `R2_READ_*`, which these do not match).
WRITE_KEY = re.compile(
    r"secrets\.R2_(?:ACCESS_KEY_ID|SECRET_ACCESS_KEY)\b"  # written out
    r"|secrets\[\s*['\"]R2_(?:ACCESS|SECRET)"  # by index
    r"|toJSON\(\s*secrets\s*\)"  # all of them
    r"|^\s*environment:\s*['\"]?compile-cache-write",  # the environment that holds them
    re.M,
)
#: Triggers that run code a branch controls.
BRANCH_CODE = re.compile(
    r"^\s{2}(?:pull_request|pull_request_target|workflow_dispatch|schedule|workflow_run):"  # block form
    r"|^on:.*(?:pull_request|workflow_dispatch|schedule|workflow_run)",  # `on: [push, ...]`
    re.M,
)


def holders(files: dict[str, str]) -> list[str]:
    """The files that name the write key, other than the writer workflow."""
    return sorted(name for name, text in files.items() if name != WRITER and WRITE_KEY.search(text))


def writer_problems(text: str) -> list[str]:
    """What is missing from the writer workflow that keeps the key on `main`."""
    problems = []
    job = jobs(text).get("fill", "")
    if not re.search(r"^    environment: compile-cache-write$", job, re.M):
        problems.append("the `fill` job must declare `environment: compile-cache-write`")
    if not re.search(r"^    if: .*github\.event_name == 'push'.*refs/heads/main", job, re.M):
        problems.append("the `fill` job must run only on a push to refs/heads/main")
    if BRANCH_CODE.search(text.split("\njobs:")[0]):
        problems.append("the writer workflow may be triggered only by a push to `main`")
    return problems


def everything() -> dict[str, str]:
    files = {p.name: p.read_text() for p in sorted(WORKFLOW_DIR.glob("*.y*ml"))}
    files.update({str(p.relative_to(GITHUB)): p.read_text() for p in sorted((GITHUB / "actions").rglob("*.yml"))})
    return files


class WriteKey(unittest.TestCase):
    def test_only_the_main_writer_names_it(self):
        self.assertEqual(holders(everything()), [], "the write key is read by one job, compile-cache.yml's `fill`")

    def test_a_pull_request_workflow_naming_it_is_flagged(self):
        leak = "on: pull_request\njobs:\n  b:\n    steps:\n      - with:\n          k: ${{ secrets.R2_SECRET_ACCESS_KEY }}\n"
        self.assertEqual(holders({"ci.yml": leak}), ["ci.yml"])

    def test_other_ways_to_reach_it_are_flagged(self):
        for leak in ("k: ${{ secrets['R2_SECRET_ACCESS_KEY'] }}", "k: ${{ toJSON(secrets) }}",
                     "    environment: compile-cache-write", "    environment: 'compile-cache-write'"):
            with self.subTest(leak=leak):
                self.assertEqual(holders({"other.yml": leak}), ["other.yml"])
        # A comment naming the environment is not a use of it.
        self.assertEqual(holders({"action.yml": "# runs in the `compile-cache-write` environment"}), [])

    def test_the_read_key_and_the_writer_pass(self):
        read_only = "k: ${{ secrets.R2_READ_ACCESS_KEY_ID }} ${{ secrets.R2_READ_SECRET_ACCESS_KEY }}"
        self.assertEqual(holders({"ci.yml": read_only, WRITER: "k: ${{ secrets.R2_ACCESS_KEY_ID }}"}), [])

    def test_the_writer_stays_on_main_in_its_environment(self):
        self.assertEqual(writer_problems(read(WRITER)), [])

    def test_a_writer_open_to_branches_is_flagged(self):
        text = read(WRITER)
        for broken, what in (
            (text.replace("    environment: compile-cache-write\n", ""), "environment"),
            (text.replace("github.ref == 'refs/heads/main'", "true"), "main"),
            (text.replace("on:\n  push:", "on:\n  pull_request:\n  push:"), "triggered"),
            (text.replace("on:\n  push:", "on: [push, workflow_dispatch]\nx:\n  push:"), "triggered"),
        ):
            with self.subTest(what=what):
                self.assertTrue(any(what in p for p in writer_problems(broken)), what)


class SharedInputs(unittest.TestCase):
    def test_the_build_variables_come_from_the_one_script(self):
        out = subprocess.run([GITHUB / "scripts" / "compile_cache.sh", "env"], capture_output=True, text=True, check=True).stdout
        lines = set(out.splitlines())
        # The registry's absolute path is part of every dependency's key: a reader
        # on another CARGO_HOME misses every entry the writer made.
        self.assertIn("CARGO_HOME=/opt/cargo", lines)
        self.assertIn("RUSTC_WRAPPER=sccache", lines)
        # sccache declines a crate compiled incrementally.
        self.assertIn("CARGO_INCREMENTAL=0", lines)

    def test_neither_side_writes_its_own_copy(self):
        for path in (GITHUB.parent / ".claude" / "hooks" / "session-start.sh", GITHUB / "actions" / "compile-cache" / "action.yml"):
            with self.subTest(path=path.name):
                self.assertNotIn("CARGO_INCREMENTAL", path.read_text(), "the variables live in compile_cache.sh alone")


if __name__ == "__main__":
    unittest.main()
