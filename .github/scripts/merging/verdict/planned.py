"""The plan a `ci` run printed, and whether it is the one its head's diff needs (#3007).

CI runs the tests a change can break (`gate_plan.py`, asked by `ci_plan.py` in the
`changes` job), so a green run says nothing by itself: it is green for the diff it
planned. `ci-gate` prints that plan as the **name of its first step**, which the jobs
listing carries, so the verdict reads it with no further call and it can never lag
behind the job it judges. One line ([`line`]):

    Plan whole: <why>.
    Plan <digest> none.
    Plan <digest> some gpu=<yes|no> crates=<a,b> tests=<c::d,e>.

The digest is of the changed paths the plan was made from ([`digest`]). [`refusal`]
holds it to the pull request's own files: a run planned for another diff (a dispatch
with a wrong `base`), one that prints no plan, and one that planned nothing though a
crate changed are each refused. A whole run answers for any diff.

`crates` are the ones the diff changes, not their dependents, which follow from them:
so one plan [`covers`] another when it holds its crates and tests. `tests` are the
modules the diff asks for by name (`c::d`), or the crate alone (`e`) where that crate ran
whole anyway for one it depends on: a merge train that ran all of `rusty` answers for a
last squash that needs `rusty::tweens`. `proved_tree.py`
asks that before a run's tree stands in for a build: the tree is the same, but the
run tested only what its own diff could break. The last `.` closes the line: one cut
short parses as no plan.
"""

from __future__ import annotations

import hashlib
import re
from dataclasses import dataclass

from merging.verdict.runlist import base

GATE = "ci-gate"
WHOLE, SOME, NONE = "whole", "some", "none"
# A longer list is written as `*`, "more than a step's name should hold": the plan then
# answers for its own diff alone.
LONGEST = 200
MANY = "*"
LINE = re.compile(r"Plan (?:(?P<whole>whole): .+|(?P<digest>[0-9a-f]{16}) (?:none|some gpu=(?P<gpu>yes|no) "
                  r"crates=(?P<crates>[\w,-]*|\*) tests=(?P<tests>[\w:,-]*|\*)))\.")
#: Where a path can only be one some crate's tests answer for.
BUILT = ("crates/", "engine/", "games/", "src/", "tests/")


@dataclass(frozen=True)
class Record:
    kind: str
    digest: str = ""
    gpu: bool = False
    crates: frozenset[str] = frozenset()
    tests: frozenset[str] = frozenset()


def digest(paths: list[str]) -> str:
    return hashlib.sha256("\n".join(sorted(set(paths))).encode()).hexdigest()[:16]


def line(paths: list[str], crates: list[str], tests: list[str], gpu: bool) -> str:
    """The line of a plan narrowed to `paths`: the crates they change, the test modules
    they ask for (a crate's name alone: it ran whole), and whether the root package's GPU tests run."""
    if not crates and not tests:
        return f"Plan {digest(paths)} {NONE}."
    held = [",".join(names) for names in (crates, tests)]
    if sum(map(len, held)) > LONGEST or any(re.search(r"[^\w:,-]", h) for h in held):
        held = [MANY, MANY]
    return f"Plan {digest(paths)} {SOME} gpu={'yes' if gpu else 'no'} crates={held[0]} tests={held[1]}."


def parse(text: str) -> Record | None:
    found = LINE.fullmatch(text)
    if not found:
        return None
    if found["whole"]:
        return Record(WHOLE)
    if found["gpu"] is None:
        return Record(NONE, found["digest"])
    names = [frozenset(n for n in found[k].split(",") if n) for k in ("crates", "tests")]
    return Record(SOME, found["digest"], found["gpu"] == "yes", *names)


def printed(jobs: list[dict]) -> Record | None:
    """The plan a run's `ci-gate` printed, or `None`."""
    steps = [s for j in jobs if base(j.get("name", "")) == GATE for s in j.get("steps") or []]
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
    if ran.kind == NONE or MANY in ran.crates | needed.crates:
        return False
    whole = ran.crates | ran.tests  # a crate's own name in either: all its tests ran
    tested = all(t in ran.tests or t.partition("::")[0] in whole for t in needed.tests)
    return needed.crates <= ran.crates and tested and (ran.gpu or not needed.gpu)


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
    built = next((p for p in sorted(paths) if p.startswith(BUILT) and not p.endswith(".md")), None)
    if ran.kind == NONE and built:
        return f"its plan ran no test, though {built} changed"
    return None
