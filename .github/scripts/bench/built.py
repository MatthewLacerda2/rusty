"""A tree already built at the heads asked for is not built again (#3131).

A timed run built two release trees before its first leg, with the graphics card
idle. `make bench-ab PR=<n> BUILD=1` compiles them ahead, and the run after it
must build nothing while neither head has moved. Cargo cannot say that by itself:
it goes by file times, and `main` merged into the PR's head again (the tree was
put back at the bare head in between) rewrites every file `main` changed, so the
same sources would compile again. So each tree notes in its own `target/` the
commits its binaries were built from ([`NOTE`]), and a build whose commits and
binaries are all there is skipped. The note is removed before a build and written
only after one that succeeded, so a build that stopped partway is built again,
and it goes with the `target/` it describes.
"""

from __future__ import annotations

import json
from pathlib import Path

from bench import trees

NOTE = "bench-built.json"


def noted(tree: Path, heads: list[str]) -> set[str]:
    """The binaries `tree` holds that were built from `heads`, `set()` for no note or an unreadable one."""
    try:
        said = json.loads((tree / "target" / NOTE).read_text())
        if said["heads"] != heads:
            return set()
        return {name for name in said["bins"] if trees.binary(tree, name).exists()}
    except (OSError, ValueError, KeyError, TypeError):
        return set()


def build(tree: Path, heads: list[str], bins: tuple[str, ...], say, jobs: int | None = None) -> Path:
    """`trees.build` of `tree`'s `bins`, skipped when they are already built from `heads`
    (`main`'s sha, or `main`'s and the PR head's); the first binary's path."""
    at = " with ".join(sha[:9] for sha in heads)
    if set(bins) <= noted(tree, heads):
        say(f"bench-ab: {tree.name} is already built at {at}: not building")
        return trees.binary(tree, bins[0])
    say(f"bench-ab: building {tree.name} at {at}")
    note = tree / "target" / NOTE
    note.unlink(missing_ok=True)
    binary = trees.build(tree, bins=bins, **({"jobs": jobs} if jobs else {}))
    note.parent.mkdir(parents=True, exist_ok=True)
    note.write_text(json.dumps({"heads": heads, "bins": list(bins)}))
    return binary
