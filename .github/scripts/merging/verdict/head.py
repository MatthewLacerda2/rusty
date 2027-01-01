"""What CI says of a branch's head, for the ready hook and `make ci-wait` (#3372).

The long test list of a branch runs once, on GitHub: its coder dispatches `ci` and `lint`
on the pushed head (`ci_wait.py`), and the ready hook (`ready_gate.py`) takes that run in
place of the stamps of the steps it ran. Both ask here, and here asks `make mergeable`'s
own code ([`decide.checked`]), so there is one reading of the runs: a draft's empty run, a
skipped one, a run of another head or planned for another diff, and a red beside a green
are each no pass.

**A run counts for the head it ran on, or for one only clean merges of `main` followed**
([`ask`]'s `earlier`), as a stamp does. The earlier commit is asked only when nothing at all
was built on the head itself: a red or a live run there is the answer.

**A runner outage is no answer** ([`runners.outage`]): a red that says nothing of the code
neither passes a head nor refuses one whose gates are stamped.
"""

from __future__ import annotations

from dataclasses import dataclass, field

from merging.verdict import decide, github, runlist, runners

GREEN, RED, GOING, NOTHING, OUTAGE, UNFIT = "green", "red", "going", "nothing", "outage", "unfit"
#: The states a workflow nothing built is in.
UNBUILT = (decide.ABSENT, decide.UNBUILT)


@dataclass
class Said:
    """`state`: [`GREEN`]; [`RED`], the code's; [`GOING`]; [`NOTHING`] built it; a runner
    [`OUTAGE`]; [`UNFIT`], green for another diff."""

    state: str
    sha: str
    lines: list[str]
    runs: list[dict] = field(default_factory=list)
    jobs: dict[int, list[dict]] = field(default_factory=dict)


def states(pull: dict, runs: list[dict], jobs: dict[int, list[dict]]) -> dict[str, tuple[str, list[str]]]:
    sha = pull.get("headRefOid", "")
    return {w: decide.assess(pull, w, runlist.runs_for(runs, sha, w), jobs) for w in runlist.WORKFLOWS}


def said(pull: dict, runs: list[dict], jobs: dict[int, list[dict]]) -> Said:
    """What the runs on `pull`'s own head say."""
    sha = pull.get("headRefOid", "")
    found = states(pull, runs, jobs)

    def answer(state: str, *which: str) -> Said:
        return Said(state, sha, [line for s, lines in found.values() if s in which for line in lines], runs, jobs)

    if any(s == decide.FAILED for s, _ in found.values()):
        if runners.outage(pull, runs, jobs):
            return answer(OUTAGE, decide.FAILED)
        return answer(GOING if runners.unread(pull, runs, jobs) else RED, decide.FAILED)
    if any(s == decide.RUNNING for s, _ in found.values()):
        return answer(GOING, decide.RUNNING)
    if any(s in UNBUILT for s, _ in found.values()):
        return answer(NOTHING, *UNBUILT)
    ok, lines = decide.checked(pull, runs, jobs, github.paths(pull))
    return Said(GREEN if ok else UNFIT, sha, lines, runs, jobs)


def ask(repo: str, pull: dict, earlier: list[str], read=None) -> Said:
    """What CI says of `pull`'s head; of the newest of `earlier` (the commits only merges of
    `main` separate from it) that anything was built on, when nothing was on the head."""
    read = read or github.evidence
    first = None
    for sha in (pull.get("headRefOid", ""), *earlier):
        at = {**pull, "headRefOid": sha}
        runs, jobs = read(repo, sha)
        found = said(at, runs, jobs)
        first = first or found
        if found.state != NOTHING or any(s not in UNBUILT for s, _ in states(at, runs, jobs).values()):
            return found
    return first


def number_of(repo: str, branch: str, fetch=None) -> int | None:
    """The open pull request whose head is `branch` of this repository, or `None`."""
    fetch = fetch or github.gh
    listed = fetch("api", f"repos/{repo}/pulls?state=open&head={repo.split('/')[0]}:{branch}&per_page=1")
    return listed[0]["number"] if listed else None
