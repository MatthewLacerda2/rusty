"""The `Done:` comment of a green shared run, and posting it (#3130).

A comment answers a `Needs:` by repeating its words after `Done:`, so the words
come from the merge queue's own reader ([`standing.owed`]), never a pattern of
ours. Of what a record owes, only a line that asks for this run is answered: it
says `test-gpu`, names no other `make` verb, asks for this run's `FILTER` (none
for what the plan picks, or the whole group), is answered by the whole group alone when it
says `ALL=1`, and, if it names an adapter, was run on that one. A software
adapter answers nothing: the line exists to get a real GPU's word.

The comment's first line is not a review record's ([`reviewed.decides`]): a
record would replace what is owed instead of answering it.
"""

from __future__ import annotations

import json
import re

import ghrest
from bench import trees
from merging.verdict import standing

SOFTWARE = ("llvmpipe", "lavapipe", "swiftshader")
MAKE = re.compile(r"\bmake[ \t]+([a-z][a-z-]*)")
ADAPTER = re.compile(r"\bADAPTER=[`'\"]?(<[^>]*>|[\w.-]+)")
ALL = re.compile(r"\bALL=[`'\"]?1\b")
FILTER = re.compile(r"\bFILTER=(?:'([^']*)'|\"([^\"]*)\"|([^\s`]+))")


def answers(need: str, filtered: str | None, adapter: str, planned: bool = False) -> bool:
    """Whether a run of `filtered` (`None`: the whole group, or, `planned`, what the plan picks
    of it) on `adapter` is what `need` asks."""
    ran = adapter.casefold()
    if not ran or any(name in ran for name in SOFTWARE):
        return False
    if "test-gpu" not in need or set(MAKE.findall(need)) - {"test-gpu"}:
        return False
    asked = FILTER.search(need)
    if (next(g for g in asked.groups() if g is not None) if asked else None) != filtered:
        return False
    if planned and ALL.search(need):
        return False
    named = ADAPTER.search(need)
    return not named or named[1].startswith("<") or named[1].casefold() in ran


def text(run: dict, pr: int, needs: list[str]) -> str:
    """PR `pr`'s comment: `run` holds `main`, `heads` (`{pr: sha}` on the tree), `seconds`,
    `counts`, `adapter`, `filtered` and `command`."""
    others = [f"#{n} ({sha[:9]})" for n, sha in run["heads"].items() if n != pr]
    lines = [f"`make test-gpu`: green on {run['heads'][pr][:9]}.", ""]
    lines += [f"Done: {need}" for need in needs] + ([""] if needs else [])
    lines += [f"- Head: {run['heads'][pr]}",
              f"- main: {run['main']}",
              f"- Also on the tree: {', '.join(others) or 'no other pull request'}",
              f"- {run['counts']} in {run['seconds']} s, adapter {run['adapter'] or 'not named by the run'}"
              + (f", FILTER='{run['filtered']}'" if run["filtered"] else ", the tests the plan picks for this tree" if run["planned"] else ""),
              "- Not run alone: the tree held the others too." if others else "- Run alone, merged with main.",
              f"- Command: `{run['command']}`"]
    return "\n".join(lines)


class GitHub:
    """What posting reads and writes; `run(argv, **kw)` is [`trees.run`], faked in tests."""

    def __init__(self, root, run=trees.run):
        self.root, self.run = root, run

    def owed(self, pr: int) -> list[str]:
        def get(path):
            return json.loads(self.run(["gh", "api", path], cwd=self.root))
        return standing.owed(ghrest.pages(get, f"repos/{ghrest.slug()}/issues/{pr}/comments") or [])

    def head(self, pr: int) -> str:
        listed = self.run(["git", "ls-remote", "origin", trees.pull_ref(pr)], cwd=self.root)
        return trees.heads(listed).get(trees.pull_ref(pr), "")

    def post(self, pr: int, body: str) -> None:
        self.run(["gh", "api", f"repos/{ghrest.slug()}/issues/{pr}/comments", "-f", f"body={body}"], cwd=self.root)


def report(run: dict, github, post: bool, say=print) -> int:
    """Prints each pull request's comment and, with `post`, posts those that answer a
    `Needs:` on a head that has not moved. 1 when GitHub failed for one, else 0."""
    code = 0
    for pr, sha in run["heads"].items():
        try:
            needs = [n for n in github.owed(pr) if answers(n, run["filtered"], run["adapter"], run["planned"])]
        except (RuntimeError, ValueError) as e:
            say(f"\n--- PR #{pr}: its comments could not be read ({e}) ---\n{text(run, pr, [])}")
            code = 1
            continue
        body = text(run, pr, needs)
        say(f"\n--- PR #{pr} ---\n{body}")
        if not post:
            continue
        try:
            if not needs:
                say(f"pr-tree: #{pr} not posted: its record owes no `Needs:` this run answers")
            elif (now := github.head(pr)) != sha:
                say(f"pr-tree: #{pr} not posted: its head moved during the run ({sha[:9]} to {now[:9]})")
            else:
                github.post(pr, body)
                say(f"pr-tree: #{pr} posted")
        except RuntimeError as e:
            say(f"pr-tree: #{pr} not posted: {e}")
            code = 1
    return code
