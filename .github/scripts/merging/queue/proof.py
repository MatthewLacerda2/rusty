"""The run that proves a head the queue takes without pushing to it (#2789).

Readying a pull request starts no build: `ready_for_review` is not among the
gating workflows' triggers. Over two weeks (#2789) the ready run proved a tree
that merged in 15 of 73 green runs; in the other 58 the queue merged `main` in
and CI built the pull request again, and in none did it catch a coder's false
claim, which the ready hook now holds (`ready_gate.py`, #2787).

So the queue proves what merges itself. A take that pushes (the head merged
with `main`) gets its run from the push, as before. A take that pushes nothing
(the head already holds `main`, or `main` moved only by Markdown, #587) has no
run of that head unless someone dispatched one, or a push while it was ready
built it: its draft's run built nothing. [`unproved`] names each gating
workflow with no run on the head that ran a gated job, none in flight and none
red, and [`ensure`] dispatches those on the branch, as `train.rails` does for a
train, then the CI wait judges the dispatched run like any other
(`verdict.runlist.runs_for` reads a run by its head commit, whatever its event).

## A draft run in flight at the take is asked about again

A run in flight is an answer only until it ends: a draft's, still queued when
the pull request turned ready and was taken, ends having built nothing, and
with readying starting no run nothing else would build that head (#2799's
review). So the take's dispatch is not the last word: [`again`] hands the CI
wait a check it runs on every poll, which dispatches each workflow that has
since come out unbuilt. `sent` keeps what this take dispatched, so a run not
yet listed is never dispatched twice; the wait's "nothing built it" grace then
counts from that dispatch, not from the take (`polling.progress`'s `asked`).

The dispatch passes `base`, the merge base of the head and `main`: the
workflows' `changes` job diffs against it, so a Markdown-only pull request
skips its build steps as a pull request's run does, and one touching a doc the
tests read (`verdict.changes.CODE_DOCS`) builds, and `ci` plans its tests from that
diff (`ci_plan.py`, #3007). A train passes its own `base`. A dispatch without one (a
proof run, the full run of `main`) builds and tests everything.
"""

from __future__ import annotations

import subprocess
import time

from merging.queue import gitio, outcomes
from merging.verdict import decide, github, runlist


# The workflow file behind each gating workflow's name, in dispatch order:
# `lint` first, since a dispatch that fails after one succeeded leaves that run
# going, and a lint run is minutes where `ci` is about 17 runner-minutes
# (#1785's review). Its keys are `runlist.WORKFLOWS`' (a test holds them equal).
FILES: dict[str, str] = {"lint": "lint.yml", "ci": "ci.yml"}

# The states that mean nothing will build the head unless asked:
# no run at all, or only runs that built nothing (a draft's).
UNBUILT = (decide.ABSENT, decide.UNBUILT)


def unproved(
    pull: dict, runs: list[dict], jobs: dict[int, list[dict]], seen: frozenset[str] | set[str] = frozenset()
) -> list[str]:
    """The workflow files to dispatch on `pull`'s head: each gating workflow
    whose runs there are absent or built nothing ([`UNBUILT`]). A run in flight,
    a red one and a pass each answer already, so none of those is dispatched,
    nor a workflow absent now but in `seen` (`polling.sighted` on an earlier
    poll): the listing flickered, and the run it dropped still answers."""
    sha = pull.get("headRefOid", "")
    states = {w: decide.assess(pull, w, runlist.runs_for(runs, sha, w), jobs)[0] for w in FILES}
    return [
        FILES[w] for w, state in states.items()
        if state in UNBUILT and not (state == decide.ABSENT and w in seen)
    ]


def dispatch(repo: str, ref: str, workflows, fields=(), runner=subprocess.run, sleep=time.sleep) -> str | None:
    """Run each of `workflows` on branch `ref` (REST, #970), with `fields` as
    its `inputs`; why not, or `None`. A transient failure is asked again on
    `verdict.github.gh`'s backoff ([`verdict.github.RETRIES`],
    [`verdict.github.transient`]); a dispatch answers no JSON, so it cannot go
    through `gh` itself."""
    inputs = [arg for name, value in fields for arg in ("-f", f"inputs[{name}]={value}")]
    for workflow in workflows:
        for wait in (*github.RETRIES, None):
            done = runner(
                ["gh", "api", "--method", "POST", f"repos/{repo}/actions/workflows/{workflow}/dispatches",
                 "-f", f"ref={ref}", *inputs],
                capture_output=True, text=True, check=False,
            )
            if done.returncode == 0:
                break
            if wait is None or not github.transient(done.stderr):
                return f"could not dispatch {workflow} on {ref}: {done.stderr.strip()}"
            sleep(wait)
    return None


def ensure(
    repo: str, pull: dict, root: str, read=None, send=None, sent: set[str] | None = None,
    seen: frozenset[str] | set[str] = frozenset(),
) -> str | None:
    """Dispatch the gating workflows nothing has built on `pull`'s head, unpushed
    this take, except those already in `sent`, which gains what was dispatched,
    and those [`unproved`] reads as flicker by `seen`; why that failed, or
    `None` (dispatched, or nothing to dispatch)."""
    read, send = read or github.evidence, send or dispatch  # looked up now, so a test's patch holds
    sent = set() if sent is None else sent
    number, head, branch = pull.get("number"), pull.get("headRefOid", ""), pull.get("headRefName", "")
    runs, jobs = read(repo, head)
    wanted = [w for w in unproved(pull, runs, jobs, seen) if w not in sent]
    if not wanted:
        return None
    base = gitio.git("merge-base", "origin/main", head, cwd=root).stdout.strip()
    if not base:
        return f"could not find where {head[:7]} left `main`, so nothing was dispatched on it."
    refused = send(repo, branch, wanted, (("base", base),))
    if refused:
        return refused
    sent.update(wanted)
    outcomes.say(f"#{number}: nothing built {head[:7]}; dispatched {', '.join(wanted)} on {branch} (#2789).")
    return None


def again(repo: str, root: str, sent: set[str], send=None):
    """The CI wait's re-check of a head taken unpushed: a function of the poll's
    `(pull, runs, jobs, seen)` that dispatches each workflow come out unbuilt
    since and not in `sent` ([`ensure`]), answering whether it dispatched and
    why a dispatch failed, or `None`. A workflow `seen` on an earlier poll and
    absent from this one is the listing's flicker, which `polling.progress`
    waits out, never a run to dispatch again."""

    def check(
        pull: dict, runs: list[dict], jobs: dict[int, list[dict]], seen: frozenset[str] | set[str] = frozenset()
    ) -> tuple[bool, str | None]:
        before = len(sent)
        refused = ensure(
            repo, pull, root, read=lambda _repo, _sha: (runs, jobs), send=send, sent=sent, seen=seen
        )
        return len(sent) > before, refused

    return check
