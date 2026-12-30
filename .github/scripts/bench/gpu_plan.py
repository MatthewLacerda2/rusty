"""Which GPU tests `make test-gpu PR=<n>` and `PRS=` run: the plan's, cut to the GPU group (#3266).

The desktop is one machine and its whole GPU group takes most of an hour, so a run asks what
CI and a coder ask (`gate_plan.py`): what can the diff between `main` and the tree under test
break? The tree is the pull requests merged with `main`, so for several it is their union.
`ALL=1` runs the whole group and `FILTER=` what it says; both skip this. What the plan cannot
place runs the group, saying why.
"""

from __future__ import annotations

import sys
from pathlib import Path

import gate_config
import gate_plan
import gate_run

WHOLE = "group(gpu*)"  # the Makefile's `GPU_TESTS`: a run of it was given no filter
PLANNED = "--planned"
#: The test that prints the adapter it ran on, which a `Done:` comment reads: run with any pick.
CANARY = "test(/(^|::)test_gpu::tests::gpu_adapter_present_when_required$/)"


def filterset(p: gate_plan.Plan) -> str | None:
    """The plan's GPU tests; `None` when it runs no engine test at all."""
    if p.fallback:
        return WHOLE
    tests = gate_run.picked(p)
    return f"{WHOLE} & ({tests} | {CANARY})" if tests else None


def plan(tree: Path, main: str, git) -> gate_plan.Plan:
    """The plan of what `tree`'s `HEAD` changes against `main`, read from the tree's own sources."""
    paths = [p for p in git(["git", "-C", str(tree), "diff", "--name-only", "--no-renames", "-z", main, "HEAD"]).split("\0") if p]
    packages = gate_plan.metadata(tree)
    if isinstance(packages, str):
        return gate_plan.Plan(fallback=packages)
    return gate_plan.of(paths, packages, root=tree, against=main,
                        printed_only=gate_config.printed_change(paths, main, root=tree))


def narrowed(argv: list[str], tree: Path, main: str, git, asked=plan) -> list[str] | None:
    """`argv` with the plan's tests in place of the whole group; `None`, said, when there are none."""
    p = asked(tree, main, git)
    tests = filterset(p)
    if tests is None:
        print("pr-tree: the plan picks no engine test for this diff, so nothing is run (ALL=1 runs the whole group)", file=sys.stderr)
        return None
    print(f"pr-tree: {'the whole GPU group: ' + p.fallback if p.fallback else 'the plan picks ' + tests} (ALL=1: the whole group)", file=sys.stderr)
    at = len(argv) - 1 - argv[::-1].index("-E")
    return [*argv[:at], "-E", tests, *argv[at + 2:]]


def canary_alone(counts: str) -> bool:
    """Whether a run's `counts` say the plan's pick held no GPU test: the canary ran, and nothing else."""
    return counts.startswith("1 test run")
