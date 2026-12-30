#!/usr/bin/env python3
"""#3130: the shared run keeps the one tree's lock and disk check, and `pr-tree.py --shared` reads its line."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import os
import signal
import subprocess
import sys
import time
import unittest
from unittest import mock

from bench import gpu_share, gpu_tree, space
from tests.bench.shared import ARGV, GitHub
from tests.bench.test_gpu_tree import SCRIPTS, Repo

SPEC = importlib.util.spec_from_file_location("pr_tree", SCRIPTS / "pr-tree.py")
pr_tree = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(pr_tree)


class Guards(unittest.TestCase):
    def test_the_lock_names_every_pull_request(self):
        root = Repo().root
        held = gpu_share.hold(root, [7, 9])
        try:
            with self.assertRaisesRegex(RuntimeError, r"PID \d+ \(PRs #7 #9\)"):
                gpu_tree.hold(root, 3)
        finally:
            held.close()

    def test_the_lock_outlives_a_killed_parent(self):
        root = Repo().root
        code = ("import sys\nfrom pathlib import Path\nfrom bench import gpu_share\n"
                "root = Path(sys.argv[1])\ntree = gpu_share.Tree(root)\n"
                "tree.path.mkdir(parents=True)\n"
                "tree.test(['sleep', '30'], 'shared', gpu_share.hold(root, [7]))\n")
        parent = subprocess.Popen([sys.executable, "-c", code, str(root)], cwd=SCRIPTS, start_new_session=True)
        try:
            time.sleep(1.5)
            parent.kill()
            parent.wait()
            with self.assertRaisesRegex(RuntimeError, "another `make test-gpu"):
                gpu_tree.hold(root, 9)
        finally:
            try:
                os.killpg(parent.pid, signal.SIGKILL)  # the run's own group: its test child, by id
            except ProcessLookupError:
                pass

    def test_a_disk_without_room_refuses_before_any_checkout(self):
        repo = Repo()
        tree = gpu_share.Tree(repo.root, free=lambda _: 3 * space.GIB)
        with self.assertRaisesRegex(RuntimeError, "refused.*needs 14.0 GiB"):
            gpu_share.run(tree, [7], ARGV, None, False, GitHub(repo.root, {}))
        self.assertFalse(tree.path.exists())

    def test_the_command_line_takes_each_pull_request_once(self):
        with mock.patch.object(gpu_share, "command", return_value=0) as ran:
            pr_tree.main(["--shared", "--post", "7", "9", "7", "--", "cargo", "-E", "f"])
        ran.assert_called_once_with([7, 9], ["cargo", "-E", "f"], True, False)
        with contextlib.redirect_stderr(io.StringIO()), mock.patch.object(gpu_share, "command") as ran:
            self.assertEqual(pr_tree.main(["--shared", "7", "x", "--", "cargo", "-E", "f"]), 2)
        ran.assert_not_called()


if __name__ == "__main__":
    unittest.main()
