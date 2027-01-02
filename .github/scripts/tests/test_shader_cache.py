#!/usr/bin/env python3
"""The software renderer's shader cache (#3414): its key, who saves it, and that it
cannot turn a run red (`.github/actions/shader-cache`, `ci.yml`, `shader_cache.py`).
"""

from __future__ import annotations

import contextlib
import io
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import shader_cache
from tests.workflows import jobs, read, repo_workflows

ACTION = Path(__file__).resolve().parents[2] / "actions" / "shader-cache" / "action.yml"
USES = "uses: ./.github/actions/shader-cache"
MAIN = "github.ref == 'refs/heads/main'"
WHOLE = "needs.changes.outputs.dev == ''"


def steps(body: str) -> list[str]:
    """A job's steps, each from its dash to the next."""
    return re.split(r"(?m)^(?=      - )", body.split("    steps:\n", 1)[-1])[1:]


def savers(text: str) -> list[str]:
    """The steps that save a shader cache, in any job."""
    return [s for body in jobs(text).values() for s in steps(body)
            if "actions/cache" in s and "cache/restore@" not in s and "shaders" in s]


def key(cpu: str, mesa: str = "25.2.8", shard: str = "2/6", run: str = "77") -> dict[str, str]:
    """What the action's `Key` step writes, run as CI does with a given CPU and Mesa."""
    script = re.search(r"(?m)^      run: \|\n((?:        .*\n|\n)+)", ACTION.read_text())[1]
    with tempfile.TemporaryDirectory() as tmp:
        for name, says in (("lscpu", cpu), ("dpkg-query", mesa)):
            tool = Path(tmp) / name
            tool.write_text(f"#!/bin/sh\ncat <<'X'\n{says}\nX\n")
            tool.chmod(0o755)
        out, env = Path(tmp) / "out", Path(tmp) / "env"
        subprocess.run(["bash", "-c", script], check=True, env={
            "PATH": f"{tmp}:{os.environ['PATH']}", "RUNNER_TEMP": tmp, "GITHUB_OUTPUT": str(out),
            "GITHUB_ENV": str(env), "GITHUB_RUN_ID": run, "SHARD": shard})
        found = dict(line.split("=", 1) for line in out.read_text().splitlines())
        assert env.read_text() == f"MESA_SHADER_CACHE_DIR={found['dir']}\n"
        return found


XEON = "Model name: Xeon 8573C\nFlags: avx512f avx512_fp16\nCPU MHz: 2000"


class Key(unittest.TestCase):
    def test_it_names_mesa_the_cpu_the_shard_and_the_run(self):
        mine = key(XEON)
        self.assertRegex(mine["key"], r"^mesa-shaders-25\.2\.8-[0-9a-f]{12}-2-of-6-77$")
        self.assertNotEqual(mine["mine"], key(XEON, mesa="26.0.8")["mine"])
        self.assertNotEqual(mine["mine"], key(XEON, shard="3/6")["mine"])

    def test_a_cpu_with_other_instructions_never_shares(self):
        # The same model with and without AVX512-FP16: CI's runners have both.
        masked = XEON.replace(" avx512_fp16", "")
        self.assertNotEqual(key(XEON)["on_cpu"], key(masked)["on_cpu"])
        self.assertNotEqual(key(XEON)["on_cpu"], key(XEON.replace("8573C", "6975P"))["on_cpu"])
        self.assertEqual(key(XEON)["on_cpu"], key(XEON.replace("2000", "3100"))["on_cpu"])

    def test_every_prefix_it_restores_by_names_the_cpu(self):
        prefixes = re.search(r"restore-keys: \|\n((?: {10}.*\n)+)", ACTION.read_text())[1].split("\n")[:-1]
        self.assertEqual([p.strip() for p in prefixes],
                         ["${{ steps.key.outputs.mine }}", "${{ steps.key.outputs.on_cpu }}"])
        found = key(XEON)
        self.assertTrue(found["key"].startswith(found["mine"]) and found["mine"].startswith(found["on_cpu"]))


class Wiring(unittest.TestCase):
    def test_only_a_whole_run_of_main_saves(self):
        found = {name: savers(text) for name, text in repo_workflows().items()}
        self.assertEqual({n: len(s) for n, s in found.items() if s}, {"ci.yml": 1})
        condition = re.search(r"(?m)^        if: (.*)$", found["ci.yml"][0])[1]
        self.assertNotIn("||", condition)
        for part in (MAIN, WHOLE, "needs.changes.outputs.engine != 'false'"):
            self.assertIn(part, condition.split(" && "))
        self.assertNotIn("cache/save@", ACTION.read_text())
        self.assertNotRegex(ACTION.read_text(), r"uses: actions/cache@")

    def test_no_step_of_it_can_fail_or_hang_a_job(self):
        ci = read("ci.yml")
        mine = [s for body in jobs(ci).values() for s in steps(body) if USES in s] + savers(ci)
        self.assertEqual(len(mine), 3)
        for step in mine:
            with self.subTest(step=step.splitlines()[0]):
                self.assertIn("        continue-on-error: true\n", step)
                self.assertRegex(step, r"(?m)^        timeout-minutes: \d$")

    def test_main_starts_empty(self):
        self.assertIn("          restore: ${{ github.ref != 'refs/heads/main' }}\n", jobs(read("ci.yml"))["build-test"])

    def test_the_trim_runs_where_the_save_does_and_gates_nothing(self):
        found = jobs(read("ci.yml"))
        trim = found["shader-cache-trim"]
        condition = re.search(r"(?m)^    if: (.*)$", trim)[1]
        self.assertTrue({MAIN, WHOLE} <= set(condition.split(" && ")))
        self.assertIn("    continue-on-error: true\n", trim)
        self.assertNotIn("shader-cache-trim", found["ci-gate"])
        for name, body in found.items():
            if name != "shader-cache-trim":
                self.assertNotIn("actions: write", body)


def cache(run: object, shard: int = 1) -> dict:
    return {"id": shard, "key": f"mesa-shaders-25.2.8-abc-{shard}-of-6-{run}", "size_in_bytes": 1}


class Trim(unittest.TestCase):
    def test_the_set_before_goes(self):
        old, new = [cache(8, 1), cache(8, 2)], [cache(9, 1)]
        self.assertEqual(shader_cache.replaced(old + new, 9), old)

    def test_a_run_that_saved_nothing_deletes_nothing(self):
        self.assertEqual(shader_cache.replaced([cache(8)], 9), [])

    def test_a_newer_runs_and_other_keys_stay(self):
        others = [cache(10), cache("x"), {"key": "v0-rust-dev-8", "id": 1, "size_in_bytes": 1}]
        self.assertEqual(shader_cache.replaced([cache(9), *others], 9), [])

    def test_it_deletes_what_it_listed_by_id(self):
        calls = []

        def gh(*args: str) -> str:
            calls.append(args)
            return '{"actions_caches": [%s, %s]}' % tuple(
                '{"id": %d, "key": "mesa-shaders-a-%d", "size_in_bytes": 1}' % (n, n) for n in (8, 9))

        with mock.patch.object(shader_cache, "gh", gh), mock.patch.object(shader_cache.ghrest, "slug", lambda: "o/r"), \
                contextlib.redirect_stdout(io.StringIO()):
            shader_cache.main(["--run", "9"])
        self.assertIn("ref=refs/heads/main", calls[0][0])
        self.assertEqual(calls[1:], [("--method", "DELETE", "repos/o/r/actions/caches/8")])


if __name__ == "__main__":
    unittest.main()
