#!/usr/bin/env python3
"""Which tests this `ci` run's `build-test` runs: the plan of `gate_plan.py`, with dependents (#3007).

`ci.yml`'s `changes` job asks once and every shard follows, so the shards, `ci-gate`
and `make mergeable` read one answer. The changed paths come from what brought the run:

- a pull request: its files, from the same listing `make mergeable` reads;
- a dispatch with `base` (the merge queue's, a merge train's) and a push to `main`:
  the diff from that commit (`--base`), both sides of a rename.

What it cannot read or place runs everything. The workflow holds the last case itself:
no output (this script failed, or was not asked) is the whole suite.

Writes to `$GITHUB_OUTPUT`: `line`, the plan as `merging/verdict/planned.py` writes it;
`engine`, `false` when no engine test runs, so no shard builds; `default` and `dev`,
each suite's nextest filter, empty for the whole suite; `doctests`; and `report`, what
`ci-gate` prints: the crates run, the ones skipped, and why. Stdlib only.
Env: `GH_TOKEN` and `GITHUB_REPOSITORY`, for a pull request.
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys

import gate_plan
import gate_run
import ghrest
from gate_plan import ROOT, ROOT_PACKAGE, Plan
from merging.verdict import planned
from proved_tree import gh_get

#: GitHub lists at most this many of a pull request's files; a longer list is unread.
LISTED = 3000


def pull_paths(repo: str, number: str, get=gh_get) -> list[str] | None:
    """The pull request's changed paths, or `None` when they could not all be read."""
    files = ghrest.pages(get, f"repos/{repo}/pulls/{number}/files")
    if not files or len(files) >= LISTED:
        return None
    return planned.changed(ghrest.pull({}, files))


def diff_paths(base: str, git=subprocess.run) -> list[str] | None:
    """The paths that differ between `base` and the checkout's commit, or `None`."""
    git(["git", "fetch", "--quiet", "--depth=1", "origin", base], cwd=ROOT, check=False)
    run = git(["git", "diff", "--name-only", "--no-renames", "-z", base, "HEAD"],
              cwd=ROOT, capture_output=True, text=True, check=False)
    return [p for p in run.stdout.split("\0") if p] if run.returncode == 0 else None


def whole(why: str) -> dict[str, str]:
    return {"line": f"Plan whole: {' '.join(why.split())}.", "engine": "true", "default": "", "dev": "", "doctests": "true",
            "report": f"runs every test: {why}"}


def report(p: Plan, names: list[str]) -> str:
    """What runs and what is skipped, each with why."""
    said = [f"runs {c}: {'the diff changes it, or a page it reads' if c in p.changed else 'it depends on a crate the diff changes'}"
            for c in p.crates]
    said += [f"runs {r.crate}'s {r.module} tests: {r.file} {'changed' if p.why[r.file] == r.file else f'reads {p.why[r.file]}'}" for r in gate_run.alone(p)]
    if p.root_skips_gpu:
        said.append(f"skips {ROOT_PACKAGE}'s GPU tests (tests/gpu/): neither a crate they reach nor what they "
                    "share changed")
    skipped = [n for n in names if n not in p.crates]
    why = "the diff changes neither it nor a crate it depends on"
    return "\n".join(said + [f"skips {n}: {why}" for n in skipped])


def named(p: Plan) -> list[str]:
    """The test modules the plan's line names: each by name, or by its crate alone when
    that runs whole for a crate it depends on, so a smaller plan's module is found in it
    (`planned.covers`). A changed crate is in the line already."""
    alone = gate_run.alone(p)
    return list(dict.fromkeys(f"{r.crate}::{r.module}" if r in alone else r.crate for r in p.readers
                              if r.module is not None and (r in alone or r.crate not in p.changed)))


def outputs(paths: list[str], p: Plan, names: list[str], r: gate_run.Recipes) -> dict[str, str]:
    """The step's outputs for plan `p` of `paths`, over the workspace's crates `names`."""
    if p.fallback:
        return whole(p.fallback)
    filters = {name: cmds[0][cmds[0].index("-E") + 1] for name, cmds in gate_run.test_steps(p, r) if name != "test-doc"}
    dev = next((f for name, f in filters.items() if name != "test-default"), "")
    gpu = ROOT_PACKAGE in p.crates and not p.root_skips_gpu
    return {"line": planned.line(paths, p.changed, named(p), gpu), "engine": "true" if filters else "false",
            "default": filters.get("test-default", ""), "dev": dev, "doctests": "true" if p.crates else "false",
            "report": report(p, names)}


def decide(paths: list[str] | None, base: str) -> dict[str, str]:
    if not paths:  # none at all is a wrong base or a failed read, never "nothing to test"
        return whole("the changed files could not all be read" if paths is None else "no changed file was found")
    packages = gate_plan.metadata()
    if isinstance(packages, str):
        return whole(packages)
    text = gate_plan.makefile_text_change(paths, base) if base else False
    p = gate_plan.plan(paths, gate_plan.members_of(packages), (ROOT / gate_plan.CI).read_text(), text,
                       uses=gate_plan.uses_of(packages))
    return outputs(paths, p, sorted(pkg["name"] for pkg in packages), gate_run.current())


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--pr", default="", help="the pull request, on its own run")
    parser.add_argument("--base", default="", help="the commit to diff against; for a pull request, its base")
    args = parser.parse_args()
    if args.pr:
        paths = pull_paths(os.environ.get("GITHUB_REPOSITORY", ""), args.pr)
        if paths and "Makefile" in paths and args.base:  # its old text is read from the base
            subprocess.run(["git", "fetch", "--quiet", "--depth=1", "origin", args.base], cwd=ROOT, check=False)
    else:
        paths = diff_paths(args.base) if args.base else None
    said = decide(paths, args.base)
    print(said["line"], said["report"], sep="\n")
    out = os.environ.get("GITHUB_OUTPUT")
    if out:
        with open(out, "a", encoding="utf-8") as sink:
            for name, value in said.items():
                sink.write(f"{name}<<__PLAN__\n{value}\n__PLAN__\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
