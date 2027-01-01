"""The decision: one workflow's state ([`assess`]) and the verdict ([`judge`]).

[`judge`] is pure over plain dictionaries and the whole of the decision; the
queue polls on the same states rather than restating them.
"""

from __future__ import annotations

from merging.verdict import absent, changes, planned, protocol, runlist


# The per-workflow states [`assess`] returns, most decisive first. A polling
# loop needs them apart: a failure is final, the rest may still change.
FAILED, RUNNING, ABSENT, UNBUILT, PASSED = (
    "failed",
    "running",
    "absent",
    "unbuilt",
    "passed",
)


def ran_something(run: dict, jobs: dict[int, list[dict]], workflow: str) -> bool:
    """Whether this run's gate passed *and* a gated job itself succeeded.

    The question `conclusion == "success"` does not answer: a draft's run
    concludes success with every gated job skipped, gate green.
    """
    gated = runlist.WORKFLOWS[workflow][1]
    ran = jobs.get(run.get("id"), [])
    gate_ok = runlist.gate_conclusion(run, jobs, workflow) == "success"
    built = any(
        runlist.base(j.get("name", "")) in gated and j.get("conclusion") == "success" for j in ran
    )
    return gate_ok and built


def assess(
    pull: dict, workflow: str, runs: list[dict], jobs: dict[int, list[dict]]
) -> tuple[str, list[str]]:
    """One workflow's state on the head commit, and the words for it.

    `runs` is every run of `workflow` on the head (see [`runlist.runs_for`]). Order is
    [`FAILED`] → [`RUNNING`] → [`ABSENT`] / [`UNBUILT`] → [`PASSED`]: a commit
    carrying a red run and a live one is already answered. A run whose jobs
    do not [`runlist.agrees`] it is over (its gate unconcluded, #1095, or any
    job it waits for still listed going, #1182) is [`RUNNING`] whatever the
    runs listing says of it ([`runlist.lagging`]): [`UNBUILT`] is judged only
    on a run every listing calls over.
    """
    short = pull.get("headRefOid", "")[:7]
    if not runs:
        return ABSENT, absent.no_run(pull, short, workflow)

    runs = runlist.by_gates(runs, jobs, workflow)

    kept = runlist.live(runs)
    failed = runlist.failed_runs(kept)
    if failed:
        run = failed[0]
        lines = [
            f"a `{workflow}` run for {short} concluded {run.get('conclusion')}.",
            f"See {run.get('html_url', 'the run')}.",
        ]
        if not runlist.agrees(run, jobs, workflow):
            lines.insert(1, f"Judged as listed, though {runlist.lag(run, jobs, workflow)} (#1182).")
        if len(kept) > 1:
            lines.append(
                f"{len(kept)} `{workflow}` runs exist for this commit; a green one"
                " beside a red one is not a pass."
            )
        return FAILED, lines

    running = runlist.unfinished(kept)
    if running:
        return RUNNING, [
            f"a `{workflow}` run for {short} is {running[0].get('status')}.",
            "Wait for it. A run in flight has not passed yet.",
        ]
    lagging = runlist.lagging(kept, jobs, workflow)
    if lagging:
        return RUNNING, [
            f"a `{workflow}` run for {short} {runlist.listed(lagging[0])}, but {runlist.lag(lagging[0], jobs, workflow)}.",
            "The two listings are read apart and one can lag the other (#1095, #1182). Waiting for the jobs listing to catch up.",
        ]

    real = [r for r in kept if ran_something(r, jobs, workflow)]
    if not real:
        gate = runlist.WORKFLOWS[workflow][0]
        return UNBUILT, [
            f"no `{workflow}` run for {short} ran a gated job.",
            f"`{gate}` can pass with every gated job skipped — that is what a"
            " run against a draft looks like — and readying starts no run"
            " (#2789), so nothing checked this commit. The queue dispatches"
            f" `{workflow}` on a head it takes without pushing; by hand,"
            f" `gh workflow run {workflow}.yml --ref <branch>`.",
        ]

    run = real[0]
    ran = jobs.get(run.get("id"), [])
    passed = [j for j in ran if j.get("conclusion") == "success"]
    lines = [f"`{workflow}` passed on {short}: {len(passed)} jobs succeeded."]
    skipped = [j["name"] for j in ran if j.get("conclusion") == "skipped"]
    if skipped:
        # Naming what did not run is the difference between this and the
        # report it was written to distrust.
        lines.append(f"Skipped: {', '.join(skipped)}.")
    going = runlist.signals(run, jobs, workflow)
    if going:
        lines.append(f"Still running, and not gating: {', '.join(going)}.")
    if len(runs) > 1:
        # Said out loud: "which run answered" is what scorsese#245 was about.
        dropped = len(runs) - len(kept)
        why = f" ({dropped} cancelled and superseded)" if dropped else ""
        lines.append(
            f"{len(runs)} `{workflow}` runs exist for this commit{why}; none"
            " failed, and this is the one that checked it."
        )
    return PASSED, lines


def judge(
    pull: dict, runs: list[dict], jobs: dict[int, list[dict]], files: list[str]
) -> tuple[bool, list[str]]:
    """Whether this pull request may be merged, and why not when it may not.

    Pure, and the whole of the decision. `pull` is [`github.pull`], `runs`
    every workflow run on the head commit (any workflow — this filters),
    `jobs` maps a run's id to its jobs (with steps), `files` is the changed
    paths. What the pull request claims is judged before any run
    ([`protocol.refusal`]): it is wrong whatever CI says. A green `ci` run answers
    only for the diff it planned its tests from ([`planned.refusal`], #3007).
    """
    sha = pull.get("headRefOid", "")
    if pull.get("isDraft"):
        return False, [
            "the pull request is a draft.",
            "CI does not check drafts, so nothing here has checked it. A draft"
            " makes no claim to pass, and readying starts no run (#2789): mark"
            " it ready once its gates are stamped, and the queue proves the tree"
            " it merges; a proof before that is `gh workflow run ci.yml --ref <branch>`.",
        ]
    refused = protocol.refusal(pull)
    if refused:
        return False, refused
    ok, lines = checked(pull, runs, jobs, files)
    return ok, lines + protocol.gates(pull) if ok else lines


def checked(
    pull: dict, runs: list[dict], jobs: dict[int, list[dict]], files: list[str]
) -> tuple[bool, list[str]]:
    """Whether CI genuinely ran what this diff needs on the head, and passed: [`judge`]'s
    reading of the runs, asked of a draft too by the ready hook and `make ci-wait` (#3372,
    `head.py`)."""
    sha = pull.get("headRefOid", "")
    states = {w: assess(pull, w, runlist.runs_for(runs, sha, w), jobs) for w in runlist.WORKFLOWS}
    for worst in (FAILED, RUNNING, ABSENT, UNBUILT):
        for state, lines in states.values():
            if state == worst:
                return False, lines

    lines = [line for _, said in states.values() for line in said]
    ci, lint = ([r for r in runlist.live(runlist.by_gates(runlist.runs_for(runs, sha, w), jobs, w)) if ran_something(r, jobs, w)]
                for w in ("ci", "lint"))
    unplanned = [planned.refusal(jobs.get(r.get("id"), []), planned.changed(pull)) for r in ci]
    if all(unplanned):
        return False, [
            f"`ci` passed on {sha[:7]}, but {unplanned[0]}.",
            "CI runs only the tests its diff can break (#3007), so a run answers for the diff it planned."
            " Dispatch `ci` on this head with no `base` (`gh workflow run ci.yml --ref <branch>`): it runs every test.",
            *lines,
        ]
    unscripted = [planned.unscripted(jobs.get(r.get("id"), []), planned.changed(pull)) for r in lint]
    if all(unscripted):
        return False, [
            f"`lint` passed on {sha[:7]}, but {unscripted[0]}.",
            "Dispatch `lint` on this head with no `base` (`gh workflow run lint.yml --ref <branch>`): it runs them.",
            *lines,
        ]
    if changes.needs_drift_run(files):
        if not any(changes.drift_ran(r, jobs) for r in ci):
            return False, [
                f"`ci` passed on {sha[:7]}, but it never ran the doc-drift tests.",
                "Every change here is Markdown, and one is a doc the tests read"
                f" ({', '.join(changes.CODE_DOCS)}), which CI's `code` filter counts as code"
                " (#525), so its build steps should have run.",
                "Dispatch `ci` on this head (`gh workflow run ci.yml --ref <branch>`):"
                " a re-run of the PR's run can skip again, citing a run of the same"
                " tree on another commit (#2333), while a dispatch always builds."
                " Locally, `make test` runs the drift tests (one `integration`"
                " binary, `autotests = false`).",
                *lines,
            ]
    elif changes.markdown_only(files):
        lines.append("Markdown-only: CI's jobs ran with their build steps skipped, by design.")
    return True, lines
