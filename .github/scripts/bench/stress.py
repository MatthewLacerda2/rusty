"""The stress yard's legs of `make bench-ab STRESS=1` (#2450): `make bench`'s scenario in three legs.

A change to the sim (physics, navigation, the ECS, animation) shows on the
fixture's stress yard, where fifty rigs and a hundred agents run, and often
not at all on a game level held by a standing camera. `make bench` compares a
tree with its own last run (`out/bench/bench.json`): no second tree, no floor.
Before this, sim PRs were compared on the yard by a shell script outside the
repository that built `play` in the PR's tree after `bench-ab` had put it back
at its bare head, so it measured the PR **without `main` merged in**: one PR's
navigation row read 18% slower because `main` held a navigation change the
PR's leg lacked. So the yard runs here, in the same three legs as the scenes
(`main`, the PR's head with `main` merged in, `main` again), on the same trees,
**before** `bench-ab` puts the PR's tree back ([`run`] is called inside its
`try`, the put-back is its `finally`; `tests/bench/test_stress_flow.py` holds
the order).

Each leg is [`RUNS`] runs by default (a yard run is seconds), each a `play`
of the leg's own tree's fixture (`<tree>/tests/fixtures/project` and its
`scenarios/bench/bench.lua`, so each tree's yard is its own, as `make bench`
runs it) into `out/bench/ab/pr-<n>/<leg>/stress/<i>/`, emptied first: `play`
compares with a `bench.json` its out folder holds, and an empty one holds none,
so neither `out/bench/bench.json` nor an older run is read or written. Every run
goes through the legs' memory-capped scope prefix and the busy check before it
(`bench-ab.py`). The section ([`section`]) is the scenes' shape
(`table.section`): each row the average of the leg's runs, the lead largest
change first, the floor from the second `main` leg, a row absent on `main` said
so, and a row whose `main` value is zero shown as its two values. The rows are
read from each run's kept `bench.json`, never its printed tables, where the
windows share row names: the first window's rows make the section, and each
later window the report declares (its `windows`, `dev::bench::window`) follows
under its own heading, with its own lead and the same floor rule, its rows
keeping their `<window>.` prefix (`firefight.cpu_ms`) so a lead line names the
window it moved in. A prefix no run declares stays among the first window's rows.
A quiet counter ([`quiet`], every `Debug.Stats` counter but the few `make bench`
always shows, #2449) gets a row only when `main` and the PR differ, as in a
scene's section, and the rest are counted in one line a window: without it a
yard section listed about 180 counters (#2463's review).
"""

from __future__ import annotations

import json
import shutil
from dataclasses import dataclass
from pathlib import Path

from bench import order, table
from bench.legs import Stopped, unwatched, until_a_failure

RUNS = 3
PROJECT = Path("tests/fixtures/project")
SCENARIO = PROJECT / "scenarios" / "bench" / "bench.lua"


@dataclass(frozen=True)
class Leg:
    name: str
    tree: Path
    binary: Path
    runs: tuple[Path, ...]


def plan(main: tuple[Path, Path], pr: tuple[Path, Path], root: Path, runs: int | None = None) -> list[Leg]:
    """One pull request's three legs, in order; `main` and `pr` are each `(tree, play binary)`."""
    return chain(main, [[("pr", pr, root / "pr")]], root, runs)


def chain(main: tuple[Path, Path], grouped: list[list[tuple]], mains: Path, runs: int | None = None) -> list[Leg]:
    """The legs in `order.sequence`: `grouped` holds each head's `(name, (tree, play binary),
    out)`, the `main` legs' reports go under `mains`."""
    n = runs or RUNS

    def leg(name, tree_bin, out):
        return Leg(name, tree_bin[0], tree_bin[1], tuple(out / table.STRESS_RUNS / str(i) for i in range(n)))
    return [leg(*head) if name is None else leg(name, main, mains / name)
            for name, head in order.sequence(grouped)]


def command(leg: Leg, out: Path) -> list[str]:
    """`play`'s command line for one run of `leg` into `out`."""
    return [str(leg.binary), "--project", str(leg.tree / PROJECT), str(leg.tree / SCENARIO), str(out)]


def run(legs: list[Leg], prefix: list[str], runner, before_each=None, alone=unwatched,
        needed=until_a_failure, after=None) -> list[tuple[Leg, int]]:
    """Every run of each leg in order through `runner(argv) -> exit code`, a leg stopping at a
    failed run; `(leg, code)` per leg begun, its last run's code. `needed` and `after` are
    `legs.run`'s.

    `before_each(leg)` is asked before every run and returns a refusal to stop on, or `None`:
    [`Stopped`] is raised with the legs finished so far, a leg stopped inside its runs not among them.
    `alone` times each run (`alone.Alone`): a disturbed one is taken again, not its whole leg."""
    done = []
    for leg in legs:
        if not needed(leg, done):
            continue
        code = 0
        for i, out in enumerate(leg.runs, start=1):
            def once(leg=leg, out=out):
                if out.exists():
                    shutil.rmtree(out)
                return runner(prefix + command(leg, out))

            said, code = alone(f"run {i} of the stress {leg.name} leg",
                               lambda: before_each(leg) if before_each else None, once)
            if said:
                raise Stopped(f"before a run of the stress {leg.name} leg: {said}", done)
            if code != 0:
                break
        done.append((leg, code))
        if after:
            after(leg)
    return done


def report(out: Path) -> dict:
    """One run's `bench.json` (`dev::bench::report::Report`), `{}` when it wrote none."""
    try:
        return json.loads((out / "bench.json").read_text())
    except (OSError, ValueError):
        return {}


def averages(leg: Leg) -> dict[str, float]:
    """Each row's average over the leg's runs that report it, in the first run's order;
    an entry that is not `[metric, {"avg": number, …}]` is skipped."""
    sums: dict[str, list[float]] = {}
    for out in leg.runs:
        for entry in report(out).get("metrics", []):
            try:
                metric, avg = entry[0], float(entry[1]["avg"])
            except (TypeError, KeyError, IndexError, ValueError):
                continue
            sums.setdefault(metric, []).append(avg)
    return {m: sum(v) / len(v) for m, v in sums.items()}


def quiet(legs: list[Leg]) -> set[str]:
    """The rows any run of `legs` marks quiet (`[metric, {"quiet": true, …}]`,
    `dev::bench::quiet`): counters a section shows only when main and the PR differ. A
    later window's row keeps its prefix and its own mark (`firefight.bones`)."""
    marked = set()
    for leg in legs:
        for out in leg.runs:
            for entry in report(out).get("metrics", []):
                try:
                    if entry[1].get("quiet"):
                        marked.add(entry[0])
                except (TypeError, AttributeError, IndexError):
                    continue
    return marked


def windows(legs: list[Leg]) -> list[str]:
    """The later windows any run of `legs` declares (`bench.json`'s `windows`,
    `dev::bench::window`), in the order first declared."""
    named = (w for leg in legs for out in leg.runs for w in report(out).get("windows", []))
    return list(dict.fromkeys(w for w in named if isinstance(w, str) and w))


def split(rows: dict[str, float], names: list[str]) -> list[dict[str, float]]:
    """`rows` as the first window's, then each of `names`' (`<window>.<row>`, the name kept
    whole so a lead line names the window it moved in)."""
    def window_of(metric: str) -> str | None:
        return next((w for w in names if metric.startswith(f"{w}.")), None)
    return [{m: v for m, v in rows.items() if window_of(m) == w} for w in [None, *names]]


def section(legs: list[Leg], missing: frozenset[str] = frozenset()) -> str:
    """The table's stress section over the three legs (main, PR, main again): the first
    window's rows, then each later window's under its own heading, each with its own lead.
    A leg named in `missing` (it did not finish, #2463) reads as no report, its runs unread."""
    present = [leg for leg in legs if leg.name not in missing]
    names = windows(present)
    per_leg = [split({} if leg.name in missing else averages(leg), names) for leg in legs]
    said = [list(dict.fromkeys(w for out in leg.runs for w in report(out).get("warnings", []))) for leg in present]
    leg_names = [n for n, leg in zip(table.LEGS, legs) if leg.name not in missing]
    runs = len(legs[0].runs)
    title = f"**stress yard** (`make bench`'s scenario, {runs} run{'s' if runs != 1 else ''} a leg, averaged)"
    hushed = quiet([leg for leg in present if leg.name != "main-again"])
    parts = [table.section(title, tuple(rows[0] for rows in per_leg),
                           table.notes_of(said, "`play`'s notes", leg_names), hushed)]
    for i, name in enumerate(names, start=1):
        parts.append(table.section(f"**stress yard, `{name}` window**", tuple(rows[i] for rows in per_leg), [],
                                   hushed))
    return "\n".join(parts)
