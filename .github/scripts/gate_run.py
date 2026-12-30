#!/usr/bin/env python3
"""`make gates`: run the steps `gate_plan.py` plans for this branch's diff.

A step is named for the stamp the ready hook asks of it: `quick-gates`, `clippy`,
`doc`, `test-<part>` (`make test`'s parts), `fuzz-check`, `deny`. So the hook's list
and this run's are one list (`steps`), and a step run alone leaves its stamp:

    make gates                  every planned step; stamps `gates` when all pass
    make gates ARGS=--plan      print the steps, what each path runs and the PR line
    make gates STEP=<step>      one step, so each fits one cloud tool call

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
    dev_shards: list[str]  # the `test` recipe's `--partition` values for the `dev` suite
    heavy: list[str]  # `HEAVY_GATES`, in order
    parts: list[str]  # `TEST_PARTS`, in order


def recipes(makefile: str, ci_yml: str) -> Recipes:
    suite = shlex.split(re.search(r"^DEFAULT_SUITE := (.*)$", makefile, re.M)[1])
    seed = re.search(r"^  PROPTEST_RNG_SEED: .* '(\d+)' ", ci_yml, re.M)[1]
    lint = next(c for c in gate_mirror.makefile_gates(makefile)["clippy"] if LINT + "Cargo.toml" in c)
    hint = re.search(r'echo "(test: cargo-nextest is not installed[^"]*)"', makefile)[1]
    dev = [c.split() for c in gate_mirror.makefile_gates(makefile)["test"] if "--features dev" in c and "--partition" in c]
    shards = [c[c.index("--partition") + 1] for c in dev]
    listed = dict(re.findall(r"^([A-Z_]+) := (.*)$", makefile, flags=re.M))
    return Recipes(suite[suite.index("-E") + 1], seed, shlex.split(lint), hint, shards,
                   listed["HEAVY_GATES"].split(), listed["TEST_PARTS"].split())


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
    out = [("test-default", [[*NEXTEST, "-E", f"({r.suite}) & ({tests})"]])]
    out += [(f"test-{part}", [[*NEXTEST, "--features", "dev", "--partition", shard, "-E", tests]])
            for part, shard in zip((x for x in r.parts if x.startswith("dev")), r.dev_shards)]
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


def summary(p: Plan, head: str) -> str:
    """The one line for the PR: what ran, what it left to CI, and what CI skips too."""
    if p.fallback:
        return f"Gates on {head}: every gate ({p.fallback}); nothing left to CI that the gates run."
    ran = ["quick-gates"] + [g for g, on in (("clippy", p.clippy), ("tools/lint clippy", p.lint_clippy),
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
    skipped = ([] if p.code else unrun) + [others] + ([] if p.fuzz else ["fuzz-check"])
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
    return "\n".join(lines + ([f"  {p.let_through}"] if p.let_through else []))


def run_step(name: str, cmds: list[list[str]], seed: str) -> tuple[bool, int]:
    """One step's commands, and its stamp; whether it passed, and its seconds."""
    own = cmds[0][0] != "make"  # a `make` verb stamps itself
    if own:
        gate_stamp.begin([name], gate_stamp.state())
    env = {"PROPTEST_RNG_SEED": seed, **os.environ}  # `make` exports it; a direct run too
    started = time.time()
    for cmd in cmds:
        print(f"== gates: {name}: {shlex.join(cmd)}", flush=True)
        if subprocess.run(cmd, cwd=ROOT, env=env).returncode != 0:
            return False, round(time.time() - started)
    if own:
        gate_stamp.end([name], gate_stamp.state(), timed=False)
    return True, round(time.time() - started)


def main(argv: list[str]) -> int:
    r = current()
    p = gate_plan.here()
    head = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=ROOT,
                          capture_output=True, text=True).stdout.strip() or "HEAD"
    line = summary(p, head)
    only = argv[argv.index("--step") + 1] if "--step" in argv else None
    if only in (None, "quick-gates"):  # before any build (#3121); a run of its own, not the planner's import
        subprocess.run([sys.executable, str(ROOT / ".github/scripts/fix_proof.py"), "--early"], cwd=ROOT)
    if "--plan" in argv:
        print(shown(p, r))
        print(line)
        return 0
    todo = steps(p, r)
    if only is not None:
        if only not in [name for name, _ in full(r)]:
            print(f"gates: no step `{only}`; `make gates ARGS=--plan` lists this branch's.")
            return 2
        todo = [(name, cmds) for name, cmds in todo if name == only]
        if not todo:
            print(f"gates: this diff plans no `{only}` step; nothing to run.")
            return 0
    if any(c[:2] == ["cargo", "nextest"] for _, cmds in todo for c in cmds) and shutil.which("cargo-nextest") is None:
        print(r.hint)
        return 1
    if only is None:
        gate_stamp.begin(["gates"], gate_stamp.state())  # the ready hook reads it
    laps: list[tuple[str, int]] = []
    for name, cmds in todo:
        passed, seconds = run_step(name, cmds, r.seed)
        laps.append((name, seconds))
        print(f"gate-time: {name} {seconds}s")
        if not passed:
            print(f"gates: {name} failed (above); fix it and run `make gates STEP={name}` again.")
            return 1
    if only is None:
        gate_stamp.end(["gates"], gate_stamp.state(), timed=False)
        print(line)
    print(gate_stamp.summary_line(laps, gate_stamp.cache_part()))  # last, so a `| tail` keeps it
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
