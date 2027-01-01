#!/usr/bin/env python3
"""#3406: a merge keeps a verdict only when it is the one git makes, on real repositories.

Must be a merge: a clean one, one whose conflict was resolved by hand, and one the `sorted`
rule resolved, asked from any directory of the clone, a shallow one included. Must not: one
with a change in a file that did not conflict, edited, added or deleted (PR #3395's). A commit
git lacks and cannot fetch is a doubt, asked again. `make shepherd` starts a review when such
a merge followed a `queue` or a `round`, and none when a plain one did.
"""

from __future__ import annotations

import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from merging.queue import update
from merging.queue.merges import Merges
from tests.dispatch.test_shepherd import Fake

LIST = "// sorted: names only\nmod a;\n{}mod z;\n"


class Real(unittest.TestCase):
    """`main` and `work` both moved from one base; each test merges `main` into `work`."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        self.repo = self.tmp / "origin"
        self.repo.mkdir()
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.email", "t@t")
        self.git("config", "user.name", "t")
        self.commit({"src/list.rs": LIST.format(""), "src/calm.rs": "calm\n", "gone.rs": "gone\n"})
        self.git("checkout", "-q", "-b", "work")
        self.reviewed = self.commit({"src/own.rs": "own\n"})
        self.git("checkout", "-q", "main")
        self.commit({"src/mains.rs": "main\n"})
        self.git("checkout", "-q", "work")

    def git(self, *args: str, ok: bool = True) -> str:
        done = subprocess.run(["git", *args], cwd=self.repo, capture_output=True, text=True, check=False)
        self.assertTrue(done.returncode == 0 or not ok, done.stderr)
        return done.stdout.strip()

    def write(self, files: dict[str, str]) -> None:
        for name, text in files.items():
            (self.repo / name).parent.mkdir(exist_ok=True)
            (self.repo / name).write_text(text)

    def commit(self, files: dict[str, str] | None = None) -> str:
        self.write(files or {})
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "c")
        return self.git("rev-parse", "HEAD")

    def merge(self, files: dict[str, str] | None = None) -> str:
        """`main` merged into `work`, `files` written into the merge commit itself."""
        self.git("merge", "-q", "--no-commit", "--no-ff", "main", ok=False)
        return self.commit(files)

    def conflict(self) -> None:
        """Both sides add to the same place of the list."""
        self.reviewed = self.commit({"src/list.rs": LIST.format("mod c;\n")})
        self.git("checkout", "-q", "main")
        self.commit({"src/list.rs": LIST.format("mod b;\n")})
        self.git("checkout", "-q", "work")

    def plain(self, sha: str, root: Path | None = None) -> bool | None:
        return Merges(str(root or self.repo)).plain(sha)


class Plain(Real):
    def test_a_clean_merge(self):
        self.assertIs(self.plain(self.merge()), True)

    def test_a_conflict_resolved_by_hand_asked_from_a_folder(self):
        self.conflict()
        sha = self.merge({"src/list.rs": LIST.format("mod by_hand;\n")})
        self.assertIs(self.plain(sha), True)
        self.assertIs(self.plain(sha, self.repo / "src"), True)

    def test_a_conflict_the_queue_resolved(self):
        self.conflict()
        self.git("merge", "-q", "main", ok=False)
        notes, _ = update.resolved_merge("work", str(self.repo), ["src/list.rs"])
        self.assertTrue(notes)
        self.assertIn("mod b;\nmod c;\n", (self.repo / "src/list.rs").read_text())
        self.assertIs(self.plain(self.git("rev-parse", "HEAD")), True)

    def test_a_change_in_a_file_that_did_not_conflict(self):
        for files in ({"src/calm.rs": "changed\n"}, {"src/new.rs": "new\n"}):
            with self.subTest(files):
                self.git("reset", "-q", "--hard", self.reviewed)
                self.assertIs(self.plain(self.merge(files)), False)

    def test_a_file_deleted_in_the_merge(self):
        self.git("merge", "-q", "--no-commit", "--no-ff", "main")
        (self.repo / "gone.rs").unlink()
        self.assertIs(self.plain(self.commit()), False)

    def test_a_change_beside_a_resolved_conflict(self):
        self.conflict()
        sha = self.merge({"src/list.rs": LIST.format("mod b;\nmod c;\n"), "src/calm.rs": "changed\n"})
        self.assertIs(self.plain(sha), False)


class Lacking(Real):
    def test_a_shallow_clone_is_given_the_history(self):
        sha = self.merge()
        clone = self.tmp / "shallow"
        self.git("clone", "-q", "--depth=1", "--branch=main", self.repo.as_uri(), str(clone))
        self.assertIs(self.plain(sha, clone), True)

    def test_parents_git_does_not_have_are_a_doubt_until_it_does(self):
        sha = self.merge()
        clone = self.tmp / "shallow"
        self.git("clone", "-q", "--depth=1", "--branch=work", self.repo.as_uri(), str(clone))
        merges, away = Merges(str(clone)), self.tmp / "away"
        self.repo.rename(away)
        self.assertIsNone(merges.plain(sha))
        away.rename(self.repo)
        self.assertIs(merges.plain(sha), True)

    def test_an_answer_is_kept(self):
        merges, sha = Merges(str(self.repo)), self.merge()
        self.assertIs(merges.plain(sha), True)
        with mock.patch.object(merges, "git", side_effect=AssertionError("asked twice")):
            self.assertIs(merges.plain(sha), True)


class Shepherd(Real):
    def start(self, word: str, head: str) -> tuple[int, str, int]:
        listed = [{"sha": s, "parents": [{"sha": p} for p in parents]} for s, *parents in
                  (line.split() for line in self.git("rev-list", "--parents", "main..work").splitlines())]
        record = {"body": f"Independent review\n\nVerdict: {word} on {self.reviewed[:7]}",
                  "author_association": "OWNER", "created_at": "2026-11-22T10:00:00Z"}
        fake = Fake(comments=[record], head=head, compare={"ahead_by": len(listed), "commits": listed})
        code, _, err = fake.run("7", plain=self.plain)
        return code, err, len(fake.created())

    def test_a_merge_that_carries_a_change_starts_a_review(self):
        head = self.merge({"src/calm.rs": "the round's fix\n"})
        for word in ("queue", "round"):
            with self.subTest(word):
                code, err, created = self.start(word, head)
                self.assertEqual((code, created), (0, 1), err)

    def test_a_plain_merge_starts_none(self):
        head = self.merge()
        for word in ("queue", "round"):
            with self.subTest(word):
                code, err, created = self.start(word, head)
                self.assertEqual((code, created), (1, 0))
                self.assertIn(f"its `{word}` verdict", err)


if __name__ == "__main__":
    unittest.main()
