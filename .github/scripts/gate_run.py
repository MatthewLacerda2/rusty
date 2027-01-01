#!/usr/bin/env python3
"""`make gates`: run the steps `gate_plan.py` plans for this branch's diff.

A step is named for the stamp the ready hook asks of it: `quick-gates`, `scripts`, `clippy`,
`doc`, `test-<part>` (`make test`'s parts), `fuzz-check`, `deny`. So the hook's list
and this run's are one list (`steps`), and a step run alone leaves its stamp:

    make gates                  every planned step; stamps `gates` when all pass
    make gates ARGS=--plan      print the steps, what each path runs and the PR line
    make gates STEP=<step>      one step, so each fits one cloud tool call
    ARGS=--since=<sha>          plan the branch's own commits after `<sha>` alone (#3335)

**`--since`** is for a commit made after a full run: `since_steps` plans only what the
branch's commits after `<sha>` can break (what `main` brought aside), and the ready hook
holds the other gates' stamps at `<sha>`. A narrowed step stamps `<step>.since`, which
says the commit it ran on *and* `<sha>`, so it is never read as a full run. `None`, and
nothing narrowed, when in doubt: `<sha>` not an ancestor, a merge of `main` that
conflicts, or a diff the plan falls back on.

A step that is a whole `make` verb runs that verb, which stamps itself; a narrowed one
(a test run's filter, `tools/lint`'s clippy alone) is stamped here. The `Gates on
<sha>:` line is what a coder pastes into the PR: what ran, on which commit, what it left
to CI and what CI skips for this diff too (its `code` and `fuzz` filters). On a bug's branch with no test the `fix-proof` job can run, it says so first
(`fix_proof.py --early`), from git alone. A run that
passes prints its `gates-summary:` times after it. The suite, the seed and the
`cargo-nextest` hint are read from the `Makefile` and `ci.yml`, so there is one copy of
each. `make gates ALL=1` is every gate, and runs nothing here. Stdlib only.
"""

from __future__ import annotations

import os
import re
import shlex
import shutil
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path

import fuzz_gate
import gate_config
import gate_content
import gate_mirror
import gate_plan
import gate_stamp
from gate_plan import CI, LINT, ROOT, Plan

MAKE = ["make", "--no-print-directory"]
NEXTEST = ["cargo", "nextest", "run", "--locked", "--no-tests=pass"]
DOCTEST = ["cargo", "test", "--doc", "--locked"]


@dataclass
class Recipes:
    """What the gates run, read from the `Makefile` and `ci.yml`."""

    suite: str  # `DEFAULT_SUITE`'s filterset
    seed: str  # the gates' proptest seed
    lint_clippy: list[str]  # the clippy recipe's `tools/lint` line
    hint: str  # the `test` recipe's missing-nextest line
    shards: dict[str, str]  # each partitioned part's `--partition` value in the `test` recipe
    dealt: set[str]  # the parts the recipe runs through `gate_mirror.SHARD_RUNNER`
    heavy: list[str]  # `HEAVY_GATES`, in order
    parts: list[str]  # `TEST_PARTS`, in order


def recipes(makefile: str, ci_yml: str) -> Recipes:
    suite = shlex.split(re.search(r"^DEFAULT_SUITE := (.*)$", makefile, re.M)[1])
    seed = re.search(r"^  PROPTEST_RNG_SEED: .* '(\d+)' ", ci_yml, re.M)[1]
    lint = next(c for c in gate_mirror.makefile_gates(makefile)["clippy"] if LINT + "Cargo.toml" in c)
    hint = re.search(r'echo "(test: cargo-nextest is not installed[^"]*)"', makefile)[1]
    shards, dealt = {}, set()
    for c in (c.split() for c in gate_mirror.makefile_gates(makefile)["test"] if "--partition" in c):
        value = c[c.index("--partition") + 1]
        k = value.removeprefix("count:").split("/")[0]
        part = ("dev" if "--features" in c else "default") + k
        shards[part] = value
        if c[: len(gate_mirror.SHARD_RUNNER)] == gate_mirror.SHARD_RUNNER:
            dealt.add(part)
    listed = dict(re.findall(r"^([A-Z_]+) := (.*)$", makefile, flags=re.M))
    return Recipes(suite[suite.index("-E") + 1], seed, shlex.split(lint), hint, shards, dealt,
                   listed["HEAVY_GATES"].split(), gate_mirror.test_parts(makefile))


def current() -> Recipes:
    return recipes((ROOT / "Makefile").read_text(), (ROOT / CI).read_text())


def named(p: Plan) -> list[str]:
    """The test modules run by name, `crate::module`."""
    return [f"{crate}::{module}" for crate, modules in p.modules.items() for module in modules]


def picked(p: Plan) -> str:
    """The nextest filterset of the tests the plan runs; no test game's unless a game asked."""
    terms = [f"package(={crate})" for crate in p.crates]
    for crate, modules in p.modules.items():
        one = modules[0] if len(modules) == 1 else f"({'|'.join(modules)})"
        terms.append(f"(package(={crate}) & test(/^{one}(::|$)/))")
    tests = " | ".join(terms)
    root = [""] if gate_content.ROOT_PACKAGE in p.crates else p.modules.get(gate_content.ROOT_PACKAGE, [])
    plays = any(f"{gate_content.PLAY_TESTS}::".startswith(f"{m}::" if m else "") for m in root)
    left_out = gate_content.unplayed(p.games) if plays else None
    return f"({tests}) - {left_out}" if left_out else tests


def test_steps(p: Plan, r: Recipes) -> list[tuple[str, list[list[str]]]]:
    """`make test`'s parts on the workspace's own feature sets, running the planned
    tests; no doctests when only a file's readers run."""
    tests = picked(p)
    if not tests:
        return []
    out = []
    for part, shard in r.shards.items():
        dev = part.startswith("dev")
        features = ["--features", "dev"] if dev else []
        chosen = tests if dev else f"({r.suite}) & ({tests})"
        if part in r.dealt:
            command = [*gate_mirror.SHARD_RUNNER, "--partition", shard, *NEXTEST, *features, "-E", chosen]
        else:
            command = [*NEXTEST, *features, "--partition", shard, "-E", chosen]
        out.append((f"test-{part}", [command]))
    if p.crates:
        out.append(("test-doc", [DOCTEST, [*DOCTEST, "--features", "dev"]]))
    return out


def full(r: Recipes) -> list[tuple[str, list[list[str]]]]:
    """Every gate, one step per heavy gate and per part of `make test`; `fuzz-check`
    asked only when the diff can break it, as `make gates ALL=1` asks it."""
    out = [("quick-gates", [[*MAKE, "quick-gates"]])]
    for gate in r.heavy:
        if gate == "test":
            out += [(f"test-{part}", [[*MAKE, "test", f"PART={part}"]]) for part in r.parts]
        elif gate == "fuzz-check":
            out.append((gate, [[*MAKE, gate, "FUZZ_CHECK=--if-changed"]]))
        else:
            out.append((gate, [[*MAKE, gate]]))
    return out


def steps(p: Plan, r: Recipes) -> list[tuple[str, list[list[str]]]]:
    """The planned steps, in `make gates ALL=1`'s order."""
    if p.fallback:
        return full(r)
    out = [("quick-gates", [[*MAKE, "quick-gates"]])]
    if p.scripts:
        out.append(("scripts", [[*MAKE, "scripts"]]))
    if p.clippy:
        out.append(("clippy", [[*MAKE, "clippy"]]))
    if p.lint_clippy:
        out.append(("clippy", [r.lint_clippy]))
    if p.doc:
        out.append(("doc", [[*MAKE, "doc"]]))
    out += test_steps(p, r)
    if p.fuzz:
        out.append(("fuzz-check", [[*MAKE, "fuzz-check"]]))
    if p.deny:
        out.append(("deny", [[*MAKE, "deny"]]))
    return out


def git(*args: str, cwd: Path = ROOT) -> str | None:
    run = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True)
    return run.stdout.strip() if run.returncode == 0 else None


def own_paths(sha: str, head: str = "HEAD", root: Path = ROOT) -> tuple[list[str], str | None] | None:
    """The paths the branch's own commits after `sha` change, and, when `head` also holds more
    of `main` than `sha` does, the tree of `sha` with that `main` merged in (their old side);
    `None` when git cannot tell the two apart."""
    if git("merge-base", "--is-ancestor", sha, head, cwd=root) is None:
        return None
    main = git("merge-base", head, "origin/main", cwd=root)
    # `sha` with the `main` that `head` holds, merged with no hand edit: what differs from it is the branch's own.
    tree = git("merge-tree", "--write-tree", sha, main, cwd=root) if main else None
    paths = fuzz_gate.diff_paths(tree, head=head, root=root) if tree else None
    return None if paths is None else (paths, tree if tree != git("rev-parse", f"{sha}^{{tree}}", cwd=root) else None)


def plan_since(paths: list[str], sha: str, merged: str | None) -> Plan:
    """`paths`' plan, a `Makefile`, manifest or nextest config read against `sha`. With `main`
    merged since, `sha` is not their old side, so none of them is narrowed; the changed types
    are read against `merged` (`own_paths`), which is."""
    packages = gate_plan.metadata()
    if isinstance(packages, str):
        return Plan(fallback=packages)
    if merged:
        return gate_plan.plan(paths, gate_plan.members_of(packages), (ROOT / CI).read_text(),
                              types=gate_plan.gate_lua.changes(paths, merged))
    return gate_plan.of(paths, packages, gate_plan.makefile_text_change(paths, sha),
                        printed_only=gate_config.printed_change(paths, sha), against=sha)


def since_steps(sha: str, r: Recipes, head: str = "HEAD", root: Path = ROOT,
                planner=plan_since) -> list[tuple[str, list[list[str]]]] | None:
    """The steps the commits after `sha` ask again: none for no change of the branch's own,
    `None` in doubt, which asks every stamp again."""
    found = own_paths(sha, head, root)
    if found is None:
        return None
    paths, merged = found
    if not paths:
        return []
    p = planner(paths, sha, merged)
    return None if p.fallback else steps(p, r)


def summary(p: Plan, head: str) -> str:
    """The one line for the PR: what ran, what it left to CI, and what CI skips too."""
    if p.fallback:
        return f"Gates on {head}: every gate ({p.fallback}); nothing left to CI that the gates run."
    ran = ["quick-gates"] + [g for g, on in ((f"scripts ({p.scripts})", p.scripts), ("clippy", p.clippy), ("tools/lint clippy", p.lint_clippy),
                                              ("doc", p.doc)) if on]
    if p.crates:
        ran.append(f"every test of {', '.join(p.crates)} and the workspace's doctests")
    modules = named(p)
    if modules:
        ran.append(f"the tests that name the change: {', '.join(modules)}")
    if p.smoke:
        ran.append(f"the smoke set ({p.smoke})")
    ran += [g for g, on in (("fuzz-check", p.fuzz), ("deny", p.deny)) if on]
    unrun = [g for g, on in (("clippy", p.clippy), ("doc", p.doc), ("deny", p.deny)) if not on]
    left = unrun if p.code else []
    others = "every other engine test" if p.crates or modules else "every engine test"
    skipped = ([] if p.code else unrun) + [others] + ([] if p.fuzz else ["fuzz-check"]) + ([] if p.scripts else ["scripts"])
    line = f"Gates on {head}: ran {'; '.join(ran)}. Left to CI: {', '.join(left) or 'nothing'}."
    line += f" Skipped by CI too: {', '.join(skipped)}." if skipped else ""
    return line + (f" {p.let_through}." if p.let_through else "")


def shown(p: Plan, r: Recipes) -> str:
    """What `--plan` prints: each step's command, and what each changed path runs."""
    lines = [f"  make gates STEP={name}  # " + " && ".join(shlex.join(c) for c in cmds)
             for name, cmds in steps(p, r)]
    by: dict[str, list[str]] = {}
    for x in p.readers:
        if x.file in p.why:
            by.setdefault(p.why[x.file], []).append(f"{x.crate}::{x.module}")
    lines += [f"  {path} runs {', '.join(dict.fromkeys(modules))}" for path, modules in by.items()]
    lines += [f"  the smoke set runs: {p.smoke}"] if p.smoke else []
    lines += [f"  scripts runs: {p.scripts}"] if p.scripts else []
    return "\n".join(lines + ([f"  {p.let_through}"] if p.let_through else []))


def run_step(name: str, cmds: list[list[str]], seed: str, since: str | None = None) -> tuple[bool, int]:
    """One step's commands, and its stamp; whether it passed, and its seconds. `since`: the
    commit a narrowed step's diff starts at."""
    own = cmds[0][0] != "make"  # a `make` verb stamps itself
    stamp = name + gate_stamp.SINCE if since else name

    def state() -> str | None:
        now = gate_stamp.state()
        return f"{now} {since}" if now and since else now

    if own:
        gate_stamp.begin([stamp], state())
    env = {"PROPTEST_RNG_SEED": seed, **os.environ}  # `make` exports it; a direct run too
    started = time.time()
    for cmd in cmds:
        print(f"== gates: {name}: {shlex.join(cmd)}", flush=True)
        if subprocess.run(cmd, cwd=ROOT, env=env).returncode != 0:
            return False, round(time.time() - started)
    if own:
        gate_stamp.end([stamp], state(), timed=False)
    return True, round(time.time() - started)


def main(argv: list[str]) -> int:
    r = current()
    asked = next((a.split("=", 1)[1] for a in argv if a.startswith("--since=")), None)
    since = None
    if asked is not None:
        since = git("rev-parse", "--verify", f"{asked}^{{commit}}")
        narrowed = since_steps(since, r) if since else None
        if narrowed is None:
            print(f"gates: cannot narrow to the commits since {asked} (not an ancestor, a merge of main that "
                  "conflicts, or a diff the plan cannot place); run without `--since`.")
            return 2
    p = gate_plan.here()
    head = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=ROOT,
                          capture_output=True, text=True).stdout.strip() or "HEAD"
    line = summary(p, head)
    only = argv[argv.index("--step") + 1] if "--step" in argv else None
    if only in (None, "quick-gates"):  # before any build (#3121); a run of its own, not the planner's import
        subprocess.run([sys.executable, str(ROOT / ".github/scripts/fix_proof.py"), "--early"], cwd=ROOT)
    if "--plan" in argv:
        if since:
            lines = [f"  make gates STEP={name} ARGS=--since={since[:10]}" for name, _ in narrowed]
            print("\n".join(lines) or f"  nothing: every stamp at {since[:10]} still holds")
            return 0
        print(shown(p, r))
        print(line)
        return 0
    todo = narrowed if since else steps(p, r)
    if only is not None:
        if only not in [name for name, _ in full(r)]:
            print(f"gates: no step `{only}`; `make gates ARGS=--plan` lists this branch's.")
            return 2
        todo = [(name, cmds) for name, cmds in todo if name == only]
        if not todo:
            print(f"gates: this diff plans no `{only}` step; nothing to run.")
            return 0
    if any("nextest" in c for _, cmds in todo for c in cmds) and shutil.which("cargo-nextest") is None:
        print(r.hint)
        return 1
    whole = only is None and since is None  # a narrowed run never touches the `gates` stamp
    if whole:
        gate_stamp.begin(["gates"], gate_stamp.state())  # the ready hook reads it
    laps: list[tuple[str, int]] = []
    for name, cmds in todo:
        passed, seconds = run_step(name, cmds, r.seed, since)
        laps.append((name, seconds))
        print(f"gate-time: {name} {seconds}s")
        if not passed:
            print(f"gates: {name} failed (above); fix it and run `make gates STEP={name}` again.")
            return 1
    if whole:
        gate_stamp.end(["gates"], gate_stamp.state(), timed=False)
        print(line)
    print(gate_stamp.summary_line(laps, gate_stamp.cache_part()))  # last, so a `| tail` keeps it
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
