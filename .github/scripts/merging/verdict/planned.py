"""The plan a `ci` run printed, and whether it is the one its head's diff needs (#3007).

CI runs the tests a change can break (`gate_plan.py`, asked by `ci_plan.py` in the
`changes` job), so a green run says nothing by itself: it is green for the diff it
planned. `ci-gate` prints that plan as the **name of its first step**, which the jobs
listing carries, so the verdict reads it with no further call and it can never lag
behind the job it judges. One line ([`line`]):

    Plan whole: <why>.
    Plan <digest> none.
    Plan <digest> some paths=<a digest of each path, end to end>.

The digest is of the changed paths the plan was made from ([`digest`]). [`refusal`]
holds it to the pull request's own files: a run planned for another diff (a dispatch
with a wrong `base`), one that prints no plan, and one that planned nothing though a
crate changed are each refused. A whole run answers for any diff.

A plan is a union over its paths, each picking its tests by itself, so over one tree one
plan [`covers`] another when it was made from all its paths: a merge train's answers for
its last squash's. The tests themselves are too many to name here. `proved_tree.py`
asks that before a run's tree stands in for a build: the tree is the same, but the
run tested only what its own diff could break. The last `.` closes the line: one cut
short parses as no plan.

**`lint` prints one too**, under `lint-gate`, for the one step its plan skips: the
tooling's own tests (#3372, `gate_scripts.py`). There `none` says they did not run, and
every other line that they did. [`unscripted`] refuses a `none` made for another diff, or
for one that changes the tooling.
"""

from __future__ import annotations

import hashlib
import re
from dataclasses import dataclass

from merging.verdict.runlist import base

GATE, LINT_GATE = "ci-gate", "lint-gate"
WHOLE, SOME, NONE = "whole", "some", "none"
# A longer list is written as `*`, "more than a step's name should hold": the plan then
# answers for its own diff alone.
LONGEST = 200
MANY = "*"
EACH = 6  # hex digits of a path's own digest: compared only between plans of one tree
LINE = re.compile(r"Plan (?:(?P<whole>whole): .+|(?P<digest>[0-9a-f]{16}) (?:none|some "
                  rf"paths=(?P<paths>(?:[0-9a-f]{{{EACH}}})+|\*)))\.")
#: Where a path can only be one some crate's tests answer for.
BUILT = ("crates/", "engine/", "games/", "src/", "tests/")

#: The tooling itself, by prefix: a change to it always runs the tooling's own tests.
TOOLING = (".github/", ".githooks/", ".claude/", "Makefile", "tools/", "docs/linting.md")


@dataclass(frozen=True)
class Record:
    kind: str
    digest: str = ""
    paths: frozenset[str] = frozenset()  # each one's digest, or `MANY`


def digest(paths: list[str]) -> str:
    return hashlib.sha256("\n".join(sorted(set(paths))).encode()).hexdigest()[:16]


def line(paths: list[str], runs: bool) -> str:
    """The line of a plan narrowed to `paths`, and whether it runs a test."""
    if not runs:
        return f"Plan {digest(paths)} {NONE}."
    held = "".join(digest([p])[:EACH] for p in sorted(set(paths)))
    return f"Plan {digest(paths)} {SOME} paths={held if len(held) <= LONGEST else MANY}."


def parse(text: str) -> Record | None:
    found = LINE.fullmatch(text)
    if not found:
        return None
    if found["whole"]:
        return Record(WHOLE)
    if found["paths"] is None:
        return Record(NONE, found["digest"])
    held = found["paths"]
    each = [MANY] if held == MANY else [held[n:n + EACH] for n in range(0, len(held), EACH)]
    return Record(SOME, found["digest"], frozenset(each))


def printed(jobs: list[dict], gate: str = GATE) -> Record | None:
    """The plan a run's gate printed, or `None`."""
    steps = [s for j in jobs if base(j.get("name", "")) == gate for s in j.get("steps") or []]
    return next((r for r in (parse(s.get("name", "")) for s in steps) if r), None)


def covers(ran: Record | None, needed: Record) -> bool:
    """Whether what `ran` tested holds all that `needed` asks for."""
    if ran is None:
        return False
    if ran.kind == WHOLE or needed.kind == NONE:
        return True
    if needed.kind == WHOLE:
        return False
    if ran.digest == needed.digest:
        return True
    if ran.kind == NONE or MANY in ran.paths | needed.paths:
        return False
    return needed.paths <= ran.paths


def answers(workflow: str, jobs: list[dict], needed: Record) -> bool:
    """Whether a run of `workflow` with these `jobs` tested what `needed` asks for."""
    if workflow == "ci.yml":
        return covers(printed(jobs), needed)
    ran = printed(jobs, LINT_GATE)
    return needed.kind == NONE or ran is not None and ran.kind != NONE


def changed(pull: dict) -> list[str]:
    """The paths `pull` changes, a renamed file's old one included, as `ci_plan.py`
    lists them; a merge train's tip carries its own (`diff`)."""
    if "diff" in pull:
        return pull["diff"]
    files = pull.get("files") or []
    return [p for f in files for p in (f.get("path"), f.get("previous")) if p]


def refusal(jobs: list[dict], paths: list[str]) -> str | None:
    """Why a run with these `jobs` does not answer for a diff of `paths`, or `None`."""
    ran = printed(jobs)
    if ran is None:
        return "its `ci-gate` printed no plan, so what it tested is not known"
    if ran.kind == WHOLE:
        return None
    if ran.digest != digest(paths):
        return f"its plan was made for another diff ({ran.digest}, and this one's is {digest(paths)})"
    # A manifest may plan no test: `gate_manifest.py` reads a comment as nothing.
    built = next((p for p in sorted(paths) if p.startswith(BUILT) and not p.endswith((".md", "/Cargo.toml"))), None)
    if ran.kind == NONE and built:
        return f"its plan ran no test, though {built} changed"
    return None


def unscripted(jobs: list[dict], paths: list[str]) -> str | None:
    """Why a `lint` run that skipped the tooling's tests does not answer for a diff of
    `paths`, or `None`. A run that printed no plan is of a workflow that always ran them:
    today's `lint-gate` is red without one."""
    ran = printed(jobs, LINT_GATE)
    if ran is None or ran.kind != NONE:
        return None
    if ran.digest != digest(paths):
        return f"it skipped the tooling's tests for another diff ({ran.digest}, and this one's is {digest(paths)})"
    tooling = next((p for p in sorted(paths) if p.startswith(TOOLING)), None)
    return f"it skipped the tooling's tests, though {tooling} changed" if tooling else None
