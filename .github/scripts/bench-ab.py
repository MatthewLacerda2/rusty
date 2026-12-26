#!/usr/bin/env python3
"""`bench-ab.py (--pr N | --prs "N M") [--project DIR] [--stress] [--scenes a,b] [--runs n] [--load-runs n] [--size WxH] [--set k=v]... [--no-editor] [--build] [--force]` (#2381).

`make bench-ab` is this: a pull request's measured rows in three legs, `main`,
the PR's head, `main` again, the second `main` leg each row's noise floor
(`bench/__init__.py` says why). `--prs` (`PRS=`, #3132) times several against
shared `main` legs (`bench/order.py`), one table each: one `main` commit, every
tree built before the first leg (stripped to its binaries and removed after its
leg when they do not all fit, `bench/room.py`), and a head that conflicts, fails
to build, is refused or whose leg fails costs only its own table. In order:

1. the refusals that need no build (`bench/refuse.py`): another timed run (an
   `flock` under `out/bench/`, refused at once), a build or a bench on the machine
   (waited out first, up to `refuse.LIMIT`, and refused only if still there, #2463);
2. room on the disk for both release builds (`bench/space.py`, #2436): a tree's
   warm `target/release` counts as built, and the refusal names `make reclaim`
   and the largest trees; not a timing refusal, so `--force` does not run past it;
   then `main` and the PR's head read from origin by sha, fetched and checked out detached under
   `.claude/worktrees/` (`bench/trees.py`), each tree locked before it is
   re-pointed (a live run's lock refuses first), `main` merged into the PR's
   tree so the legs differ by the PR's diff alone, `main` built;
3. `main`'s binary asked what it can do (`--help`: a `main` from before
   `--pending-imports` or `--set` merged has neither), and asked its
   un-imported textures (`bench-scenes --pending-imports`);
4. the PR built and asked the same, then the texture refusals from both answers
   together (`refuse.textures`: two builds that disagree are told apart from a
   project never imported), then the three legs (`bench/legs.py`), each in a
   memory-capped scope where the machine has one, the machine checked again
   (and waited out) before each, under `--force` too; each leg and yard run takes
   its turn with the merge queue's compile and is timed again, once, when a
   compiler ran beside it (`bench/alone.py`, #3131);
   `--stress` (#2450) then runs the fixture's stress yard in its own three legs
   (`bench/stress.py`), `play` built beside `bench-scenes` in the same cargo
   invocation, **while the PR's tree still holds `main` merged in**; without
   `--project` only the stress legs run, no `bench-scenes` is built and the
   texture refusals do not apply;
5. the table (`bench/table.py`, `bench/report.py`), printed and kept as
   `out/bench/ab/pr-<n>/table.md`, beside each leg's reports; the PR's tree
   put back at its head and the trees unlocked, each only if this run locked it.
   A run stopped by a refusal before a leg, or by a failed leg, still writes the
   table from the legs that finished (`report.stopped_header`; #2463: PR #2439's run
   lost 19 minutes of measured legs to a `cargo-fmt` before its third), its
   header naming the legs that did not; a later run never reuses them (each leg's
   folder is emptied before it runs).

`--build` (`BUILD=1`, #3131) stops once both trees are built, every binary a timed
run could want; it may run beside `make test-gpu` (`bench/ahead.py`). A tree built
at the heads a run asks for is not built again (`bench/built.py`).

`--force` runs past a refusal and the table lists each one it ran past. Exits 0 when every
pull request named got its table from every leg, 1 on a refusal, a failed leg or one left
out (each table with any leg finished is still written), 2 on a usage error.
"""

from __future__ import annotations

import argparse
import os
import platform
import shutil
import subprocess
import sys
from pathlib import Path

from bench import ahead, alone, built, legs, order, refuse, report, room, space, stress, trees


def args(argv):
    p = argparse.ArgumentParser(prog="bench-ab.py")
    p.add_argument("--pr", type=int)
    p.add_argument("--prs")
    p.add_argument("--project", type=Path)
    p.add_argument("--stress", action="store_true")
    p.add_argument("--scenes")
    p.add_argument("--runs", type=int)
    p.add_argument("--load-runs", type=int, dest="load_runs")
    p.add_argument("--size")
    p.add_argument("--set", action="append", default=[], dest="sets")
    p.add_argument("--no-editor", action="store_true", dest="no_editor")
    p.add_argument("--build", action="store_true")
    p.add_argument("--force", action="store_true")
    a = p.parse_args(argv)
    if (a.pr is None) == (a.prs is None):
        p.error("give one of --pr N (PR=N) and --prs \"N M\" (PRS=\"N M\")")
    named = a.prs.split() if a.pr is None else [str(a.pr)]
    if not named or not all(n.isdigit() for n in named) or len(set(map(int, named))) != len(named):
        p.error(f"--prs {a.prs!r}: pull request numbers, each once")
    a.prs = [int(n) for n in named]
    if a.runs is not None and a.runs < 1:
        p.error(f"--runs {a.runs}: a leg takes at least one run")
    if a.project is None and not (a.stress or a.build):
        p.error("give --project DIR (the project's scenes), --stress (the fixture's stress yard), or both")
    scene_flags = [f for f, v in (("--scenes", a.scenes), ("--load-runs", a.load_runs), ("--size", a.size),
                            ("--set", a.sets), ("--no-editor", a.no_editor)) if v]
    if a.project is None and scene_flags and not a.build:
        p.error(f"{', '.join(scene_flags)} ask(s) the scenes' bench: give --project DIR, or leave them out for "
                "the stress yard alone")
    for pair in a.sets:
        if "{" in pair:  # make splits SET on spaces and the shell eats its quotes: no JSON objects
            p.error(f"--set {pair}: a JSON object value is not taken; set each field by its dotted key "
                    "(ssao.high.radius=1.5)")
    return a


def ps() -> str:
    return subprocess.run(["ps", "-A", "-o", "pid=,comm="], text=True, capture_output=True).stdout


class Gate:
    """Each refusal stops the run, or with `--force` is noted for the table, once: the busy
    check before every stress run would otherwise say one held-over build a run (#2462's review).
    Under `--force` a busy wait runs out once a run (`waits`): beside a long build every later
    check would otherwise sleep the whole `refuse.LIMIT` again (#2463's review)."""

    def __init__(self, force: bool):
        self.force, self.overridden, self.waits = force, [], True
        self.about: dict[str, set] = {}  # each of `overridden` -> what it was about

    def check(self, said: str | None, about: int | str | None = None) -> None:
        """`about`: the pull request or leg `said` concerns, `None` for the whole run; a
        table lists only its own (`report.overrides`)."""
        if not said:
            return
        if not self.force:
            sys.exit(f"bench-ab: refused: {said}\n(FORCE=1 runs anyway, and the table says so)")
        line = said.splitlines()[0]
        self.about.setdefault(line, set()).add(about)
        if line in self.overridden:
            return
        print(f"bench-ab: FORCE=1 runs past: {said}", file=sys.stderr)
        self.overridden.append(line)

    def leg(self, name: str, said: str | None) -> str | None:
        """The busy check before leg `name`: the refusal to stop on, or under `--force` noted, `None`."""
        if said and self.force:
            self.check(f"before the {name} leg: {said}", name)
            return None
        return said


def quiet(me: int, gate: Gate) -> str | None:
    """The busy refusal once `refuse.settle` has waited for the machine (unless `gate` has
    outwaited one under `--force` already), or `None` when it went quiet."""
    found = refuse.settle(lambda: refuse.busy(ps(), me), lambda line: print(line, file=sys.stderr), gate.waits)
    if found and gate.force:
        gate.waits = False
    return refuse.busy_refusal(found)


def capped_scope() -> tuple[list[str], str]:
    """The scope prefix the legs run under, probed once."""
    if platform.system() != "Linux" or not shutil.which("systemd-run"):
        return legs.scope(None, False)
    try:
        cap = legs.available_bytes(Path("/proc/meminfo").read_text())
    except OSError:
        cap = None
    cap = None if cap is None else int(cap * legs.CAP_FRACTION)
    if cap is None:
        return legs.scope(None, True)
    # Probed with the cap set: a user manager without the memory controller
    # delegated takes a plain scope and ignores the limit, and refuses this one.
    probe = subprocess.run(["systemd-run", "--user", "--scope", "--quiet", "-p", f"MemoryMax={cap}", "--", "true"],
                           capture_output=True)
    return legs.scope(cap, probe.returncode == 0)


def ask_binary(binary: Path, project: Path, sets: tuple[str, ...], build: str) -> tuple[str, str | None]:
    """Refuse a binary that cannot take what the run asks; else its answer on the project's
    un-imported textures (`refuse.pending_answer`, `("cannot", why)` when it has no check)."""
    shown = subprocess.run([str(binary), "--help"], text=True, capture_output=True)
    hard, soft = refuse.flags_refusal(shown.stdout + shown.stderr, binary, sets)
    if hard:
        sys.exit(f"bench-ab: refused: {hard}")
    if soft:
        return "cannot", soft
    # stdout alone: the list; `[Project] Opened …` and engine warnings go to stderr
    pending = subprocess.run([str(binary), "--project", str(project), "--pending-imports"],
                             text=True, capture_output=True)
    return refuse.pending_answer(build, pending.returncode, pending.stdout)


def check_textures(main: tuple[str, str | None], pr: tuple[str, str | None], gate: Gate,
                   number: int | None = None) -> bool:
    """Every texture refusal through `gate`; whether `gpu_mb` and the load rows compare."""
    refusals, comparable = refuse.textures(main, pr)
    for said in refusals:
        gate.check(said, number)
    return comparable


def say(line: str) -> None:
    print(line, file=sys.stderr)


def settled(me: int, gate: Gate, root: Path, building: bool) -> list:
    """The checks before any build, and the builds still to fit on the disk besides this
    run's: beside a live `make test-gpu`, `BUILD=1` asks for memory and counts that run's."""
    if not building:
        gate.check(quiet(me, gate))
        return []
    if not ahead.testing(root):
        found = refuse.settle(lambda: ahead.benches(ps(), me), say, gate.waits)
        gate.check(refuse.busy_refusal(found))
        return []
    short = ahead.memory_refusal()
    if short:
        sys.exit(f"bench-ab: refused: {short}")
    return [(trees.path(root, trees.GPU_TREE), "debug")]


def main(argv) -> int:
    a = args(argv)
    project = a.project.expanduser().resolve() if a.project else None
    if project is not None and not project.is_dir():
        sys.exit(f"bench-ab: no project at {project}")
    bins = ((trees.BENCH,) if project else ()) + ((trees.PLAY,) if a.stress else ())
    if a.build:  # built ahead for whatever the timed run asks
        bins = trees.BUILT
    jobs = ahead.jobs() if a.build else None
    several = len(a.prs) > 1
    asked = f'PRS="{" ".join(map(str, a.prs))}"' if several else f"PR={a.prs[0]}"
    me, gate = os.getpid(), Gate(a.force)
    root = trees.main_checkout()
    held, said = refuse.hold(root / refuse.LOCK)
    gate.check(said)
    if a.build and held is not None:
        ahead.mark(held, *a.prs)
    locked: list[Path] = []
    shas: dict[int, str] = {}
    dropped: dict[int, str] = {}
    tight: frozenset = frozenset()  # the PR trees a full disk strips and removes (`bench/room.py`)

    def pr_tree(pr: int) -> Path:
        return trees.path(root, trees.pr_tree(pr))

    def attempt(pr: int, go):
        """`go()` for pull request `pr`: with several, its refusal or failure leaves it out."""
        try:
            return go()
        except (RuntimeError, SystemExit) as e:
            if not several:
                raise
            text = str(e)
            dropped[pr] = space.full(text, root, subprocess.run) if space.said_full(text) else text
            say(f"bench-ab: PR #{pr} left out: {dropped[pr]}")
            if pr_tree(pr) in tight:  # no leg will run it: its room is the next build's
                room.remove(root, pr_tree(pr), me, locked, say)
            return None

    try:
        beside = settled(me, gate, root, a.build)
        if several:
            main_sha, found, gone = trees.fetch_all(a.prs, again=f"`make bench-ab {asked}`")
            shas.update(found)
            for pr, why in gone.items():
                dropped[pr] = why
                say(f"bench-ab: PR #{pr} left out: {why}")
            tight = room.check(root, list(shas), bins, shas, main_sha, beside, asked)
        else:  # refused before anything is fetched
            tight = room.check(root, a.prs, bins, shas, None, beside, asked)
            main_sha, shas[a.prs[0]] = trees.fetch(a.prs[0], again=f"`make bench-ab {asked}`")
        # holding the timed-run flock, every bench-ab lock found is a dead run's (`trees.lock`)
        exclusive = held is not None
        main_tree = trees.take(root, trees.MAIN_TREE, main_sha, me, locked, exclusive=exclusive)
        merged = {}
        for pr in [pr for pr in a.prs if pr in shas]:
            def checked_out(pr=pr):
                trees.take(root, trees.pr_tree(pr), shas[pr], me, locked, exclusive=exclusive)
                return trees.merge_main(pr_tree(pr), pr, main_sha)
            sha = attempt(pr, checked_out)
            if sha is not None:
                merged[pr] = sha
        main_bin = built.build(main_tree, [main_sha], bins, say, jobs)

        def build(pr: int, jobs=None) -> Path:
            binary = built.build(pr_tree(pr), [main_sha, shas[pr]], bins, say, jobs)
            if pr_tree(pr) in tight:
                room.strip(pr_tree(pr))
            return binary

        if a.build:
            done = [pr for pr in merged if attempt(pr, lambda: build(pr, jobs)) is not None]
            if done:
                named = ", ".join(f"PR #{pr}" for pr in done)
                print(f"bench-ab: {named} and main are built; `make bench-ab {asked}` without BUILD=1 times them")
            return 1 if dropped else 0
        main_said = ask_binary(main_bin, project, tuple(a.sets), "main") if project else None
        ready = {}  # pr -> (its binary, whether gpu_mb and the load rows compare)
        for pr in merged:
            def prepared(pr=pr):
                say(f"bench-ab: PR #{pr} {shas[pr][:9]} with main merged in is {merged[pr][:9]}")
                binary = build(pr)
                comparable = project is None or check_textures(
                    main_said, ask_binary(binary, project, tuple(a.sets), "the PR"), gate, pr)
                return binary, comparable
            found = attempt(pr, prepared)
            if found is not None:
                ready[pr] = found
        if not ready:
            say("bench-ab: no pull request left to time: no table")
            return 1

        ab = root / "out" / "bench" / "ab"
        mains = ab / report.SHARED_MAINS if several else ab / f"pr-{a.prs[0]}"
        if several:
            shutil.rmtree(mains, ignore_errors=True)
        name = {pr: f"pr-{pr}" if several else "pr" for pr in ready}
        grouped = order.groups(list(ready))
        names = [[name[pr] for pr in group] for group in grouped]

        def heads(of):
            return [[(name[pr], of(pr), ab / f"pr-{pr}" / "pr") for pr in group] for group in grouped]

        plan = legs.chain(main_bin, heads(lambda pr: ready[pr][0]), mains) if project else []
        yard = stress.chain((main_tree, trees.binary(main_tree, trees.PLAY)),
                            heads(lambda pr: (pr_tree(pr), trees.binary(pr_tree(pr), trees.PLAY))),
                            mains, a.runs) if a.stress else []
        tables = []
        for group in grouped:
            for pr in group:
                before, after = order.around(names)[name[pr]]
                three = (before, name[pr], after)
                tables.append(report.Table(
                    pr, shas[pr], merged[pr], ready[pr][1],
                    [next(leg for leg in plan if leg.name == n) for n in three] if plan else [],
                    [next(leg for leg in yard if leg.name == n) for n in three] if yard else [],
                    [other for other in group if other != pr]))
        prefix, scope = capped_scope()
        print(f"bench-ab: {scope}", file=sys.stderr)
        ask = legs.Ask(project, a.scenes, a.runs, a.size, tuple(a.sets), a.load_runs, a.no_editor)

        def before(label):
            return lambda leg: gate.leg(label + leg.name, quiet(me, gate))

        def runner(argv):
            return subprocess.run(argv).returncode

        def over(leg):  # its last leg is done: a tree made for a full disk goes
            for pr in ready:
                if leg.name == name[pr] and pr_tree(pr) in tight:
                    room.remove(root, pr_tree(pr), me, locked, say)

        timing = alone.Alone(trees.common_dir(root), lambda: refuse.compilers(ps(), me), say, retime=not a.force)
        done, stopped = [], None
        try:
            done = legs.run(plan, ask, prefix, runner, before(""), timing, order.needed(names),
                            None if yard else over)
            finished = [leg for leg, code in done if code == 0]
            whole = [name[t.pr] for t in tables if all(leg in finished for leg in t.scenes)]
            # the PRs' trees still hold main merged in: `finally` puts them back only after this
            done += stress.run(yard, prefix, runner, before("stress "), timing, order.needed(names, whole), over)
        except legs.Stopped as e:
            done, stopped = done + e.done, str(e)
        what = f"project `{project.name}`" if project else "the stress yard alone"
        overridden = {line: gate.about[line] for line in gate.overridden}
        run = report.Run(what, main_sha, scope, tuple(a.sets), overridden, timing.about, stopped)
        code = report.write(ab, tables, run, done, several, say)
        return 1 if dropped else code
    except RuntimeError as e:
        said = str(e)
        print(f"bench-ab: {space.full(said, root, subprocess.run) if space.said_full(said) else said}",
              file=sys.stderr)
        return 1
    finally:
        # a leg skipped or never reached leaves its tree; `BUILD=1` keeps what it built
        for tree in () if a.build else tight:
            room.remove(root, tree, me, locked, say)
        for pr, sha in shas.items():
            tree = pr_tree(pr)
            if tree not in locked:
                continue
            try:  # back at the PR's own head, so reclaim judges it by the PR's commit
                trees.run(["git", "-C", str(tree), "checkout", "--quiet", "--detach", sha])
            except RuntimeError as e:
                print(f"bench-ab: {tree} not put back at the PR's head: {e}", file=sys.stderr)
        for tree in locked:
            trees.unlock(root, tree, me)
        if held is not None:
            held.close()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
