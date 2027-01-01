"""Whether a merge commit is the merge git would have made, asked of git (#3406).

PR #3395 had its `Verdict: queue`; its coder then answered a round's findings
inside the next merge of `main` (`9b2338d`, 339 lines over 16 files), and the
verdict stood on code nobody had read, since any two-parent commit was taken
for a merge. So each merge [`verdict.standing.merges_only`] meets is made again,
`git merge-tree --write-tree <parent 1> <parent 2>`, and is a merge only when
its tree is that one or differs from it **in files that merge conflicted in
alone** ([`Merges.plain`]): a resolution, by hand or by the `sorted` rule
([`queue.conflict.resolve`]), is in those. Anything else is a change of its own.

**What git cannot answer is a doubt**, `None`: a commit it does not have and
cannot fetch, a git older than 2.38, parents with no common history. A doubt is
never kept, so the next listing asks again; an answer is, for the life of the
process, since a commit never changes. A fetch is tried once, not on
[`gitio.remote`]'s backoff: asking again is the retry.

`merge-tree` names the conflicted files from the directory it runs in and
`diff-tree` names them from the top, so both are asked at the top ([`Merges.git`]).

A shallow clone (a cloud session's) is given its whole history first: with part
of it `merge-tree` finds no merge base, or an older one, and makes another tree.
"""

from __future__ import annotations

import os

from merging.queue import gitio

HERE = os.path.dirname(os.path.abspath(__file__))


class Merges:
    """`root` is any directory of the clone to ask."""

    def __init__(self, root: str = HERE):
        self.root, self.top = root, ""
        self.known: dict[str, bool] = {}

    def plain(self, sha: str) -> bool | None:
        """Whether the two-parent commit `sha` holds only what merging its parents
        gives, or a resolution of that merge's conflicts; `None` in doubt."""
        if sha not in self.known:
            answer = self.asked(sha) if self.fetched(sha) else None
            if answer is None:
                return None
            self.known[sha] = answer
        return self.known[sha]

    def git(self, *args: str) -> tuple[int, str]:
        if not self.top:
            self.top = gitio.git("rev-parse", "--show-toplevel", cwd=self.root).stdout.strip()
        done = gitio.git(*args, cwd=self.top or self.root)
        return done.returncode, done.stdout

    def fetched(self, sha: str) -> bool:
        """Whether the clone holds `sha` and its whole history, fetched if it lacked them."""
        shallow = self.git("rev-parse", "--is-shallow-repository")[1].strip() != "false"
        if shallow or self.git("cat-file", "-e", f"{sha}^{{commit}}")[0] != 0:
            return self.git("fetch", "--quiet", "--no-tags", *["--unshallow"] * shallow, "origin", sha)[0] == 0
        return True

    def asked(self, sha: str) -> bool | None:
        status, out = self.git("merge-tree", "--write-tree", "--name-only", "--no-messages", "-z", f"{sha}^1", f"{sha}^2")
        if status not in (0, 1):  # 1 is a merge with conflicts, anything else a git that could not
            return None
        tree, *conflicted = [part for part in out.split("\0") if part]
        status, out = self.git("diff-tree", "-r", "-z", "--name-only", "--no-renames", tree, sha)
        if status != 0:
            return None
        return {path for path in out.split("\0") if path} <= set(conflicted)
