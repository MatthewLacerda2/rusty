"""One table for each pull request of a `make bench-ab` run (#2381, #3132), from the legs
that finished.

A pull request's table is read from three legs: the `main` leg before its head's, its
head's, and the `main` leg after (`bench/order.py`). With one pull request they are
`out/bench/ab/pr-<n>/{main,pr,main-again}/`. With several the `main` legs are shared
and run into `out/bench/ab/main-legs/`; each pull request's two are copied into its own
folder after the table is made, so every `pr-<n>/` holds the reports its table came
from. The header names the other heads that ran between those two `main` legs, and
carries only the notes about this table's own legs and the `FORCE=1` overrides of its own
legs, its own pull request or the whole run.
"""

from __future__ import annotations

import shutil
from dataclasses import dataclass, field
from pathlib import Path

from bench import stress, table

SHARED_MAINS = "main-legs"


@dataclass
class Table:
    """What one pull request's table is made from: its three scene legs and yard legs
    (`[]` where the run has none) and the header's facts."""
    pr: int
    head: str
    merged: str
    comparable: bool
    scenes: list = field(default_factory=list)
    yard: list = field(default_factory=list)
    between: list = field(default_factory=list)  # the other pull requests between its `main` legs


@dataclass(frozen=True)
class Run:
    """What every table of a run shares."""
    what: str
    main_sha: str
    scope: str
    sets: tuple[str, ...]
    overridden: dict  # each refusal `FORCE=1` ran past -> what it was about (`bench-ab.py`'s `Gate`)
    notes: list  # `alone.Alone.about`: `(what was timed, the header line)`
    stopped: str | None  # why the run stopped before a leg, if it did


def stopped_header(why: str, plan: list, finished: list, yard_lost: list) -> list[str]:
    """The header lines of a table written from a stopped run: why, which legs did not
    finish (`yard_lost`: the stress legs that did not), and whether either section is left
    without its floor (the yard's legs run in order, so any lost one takes its last)."""
    lost = [leg.name for leg in plan if leg not in finished] + ["stress " + leg.name for leg in yard_lost]
    floorless = [what for what, gone in (("the scenes", bool(plan) and plan[-1] not in finished),
                                         ("the stress yard", bool(yard_lost))) if gone]
    lines = [f"- **this run stopped** ({why}): the {', '.join(lost)} leg{'s' if len(lost) != 1 else ''} "
             "did not finish, so their columns are empty"]
    if floorless:
        lines.append(f"- **no floor** for {' and '.join(floorless)}: no change there is judged")
    return lines


def why_short(t: Table, done: list, stopped: str | None) -> str | None:
    """Why `t` lacks a leg, `None` when every one of its legs finished."""
    mine = t.scenes + t.yard
    finished = [leg for leg, code in done if code == 0]
    if all(leg in finished for leg in mine):
        return None
    failed = [("stress " if isinstance(leg, stress.Leg) else "") + leg.name
              for leg, code in done if code != 0 and leg in mine]
    said = [f"the {', '.join(failed)} leg failed"] if failed else []
    said += [stopped] if stopped else []
    return "; ".join(said) or "the last leg failed"


def about(t: Table, notes: list) -> list[str]:
    """The notes on `t`'s own legs."""
    scenes = {f"the {leg.name} leg" for leg in t.scenes}
    yard = tuple(f"of the stress {leg.name} leg" for leg in t.yard)
    return [line for what, line in notes if what in scenes or (yard and what.endswith(yard))]


def overrides(t: Table, overridden: dict) -> list[str]:
    """The refusals run past that a run of `t` alone would list: run-wide (`None`), `t`'s pull
    request's, or before one of its legs."""
    mine = {None, t.pr, *(leg.name for leg in t.scenes), *(f"stress {leg.name}" for leg in t.yard)}
    return [line for line, about_what in overridden.items() if about_what & mine]


def text(t: Table, run: Run, done: list, why: str | None) -> str:
    finished = [leg for leg, code in done if code == 0]
    header = [f"`make bench-ab` PR #{t.pr}, {run.what}; floor = main again against main",
              f"- main: {run.main_sha[:9]}; PR head: {t.head[:9]}, measured with main merged in ({t.merged[:9]})",
              f"- {run.scope}"]
    ran = {leg.name for leg, _ in done}
    between = [f"PR #{n}" for n in t.between if f"pr-{n}" in ran]
    if between:
        header.append(f"- also run between this table's two main legs: {', '.join(between)}")
    header += [] if t.comparable else ["- **gpu_mb and the load rows are not comparable**: the two builds "
                                       "disagree on the texture cache, so one leg loaded textures uncompressed"]
    header += [f"- overridden for the run (--set): {', '.join(run.sets)}"
               + (" (the scenes only: the stress yard runs at its own)" if t.yard else "")] if run.sets else []
    header += [f"- FORCE=1 ran past: {o}" for o in overrides(t, run.overridden)]
    header += about(t, run.notes)
    yard_lost = [leg for leg in t.yard if leg not in finished]
    header += stopped_header(why, t.scenes, finished, yard_lost) if why else []
    legs_dirs = tuple(leg.out if leg in finished else None for leg in t.scenes)
    scenes = table.scenes_of_all(legs_dirs[:2]) if t.scenes else []
    header += table.count_changes(scenes, legs_dirs)
    lost = frozenset(leg.name for leg in yard_lost)
    return table.render(scenes, legs_dirs, header, (stress.section(t.yard, lost),) if t.yard else ())


def keep_mains(out: Path, t: Table, done: list) -> None:
    """The shared `main` legs' reports into `out`, under the names a run of one gives them."""
    ran = [leg for leg, _ in done]
    for i, name in ((0, "main"), (-1, "main-again")):
        shutil.rmtree(out / name, ignore_errors=True)
        for legs in (t.scenes, t.yard):
            if not legs or legs[i] not in ran:
                continue
            source = legs[i].out if legs is t.scenes else legs[i].runs[0].parent.parent
            if source.is_dir():
                shutil.copytree(source, out / name, dirs_exist_ok=True)


def write(ab: Path, tables: list[Table], run: Run, done: list, several: bool, say) -> int:
    """Writes and prints each table with any leg finished; 0 when all have every leg."""
    finished = [leg for leg, code in done if code == 0]
    code, floorless = 0, {}
    for t in tables:
        why = why_short(t, done, run.stopped)
        if why is not None:
            code = 1
            say(f"bench-ab: {f'PR #{t.pr}: ' if several else ''}stopped: {why}")
            mains = [leg for three in (t.scenes, t.yard) for leg in three[:1] + three[-1:]]
            for leg, result in done:
                if result != 0 and leg in mains:
                    floorless.setdefault(leg.name, set()).add(t.pr)
            if not any(leg in finished for leg in t.scenes + t.yard):
                say(f"bench-ab: {f'PR #{t.pr}: ' if several else ''}no leg finished: no table")
                continue
        out = ab / f"pr-{t.pr}"
        made = text(t, run, done, why)
        out.mkdir(parents=True, exist_ok=True)
        (out / "table.md").write_text(made)
        if several:
            keep_mains(out, t, done)
        print(made)
    for name, prs in floorless.items() if several else ():
        say(f"bench-ab: the {name} leg failed: no floor for PR {', '.join(f'#{n}' for n in sorted(prs))}")
    return code
