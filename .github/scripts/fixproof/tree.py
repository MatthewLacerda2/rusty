"""The merge base with only the pull request's test files laid over it.

`git` is the caller's: `git(args, cwd) -> (returncode, stdout)`. Nothing here
builds or runs a test.

A new Rust test file is compiled only when a `mod` names it, and that line sits
in the module above it, often a source file the fix changed (`#[cfg(test)] mod
budget_tests;` in `mod.rs`). Laying the test file over the merge base alone
would build without it, so its test would never run and never fail. [`declare`]
copies that declaration, and the attributes above it, from the head onto the
end of the merge base's copy of the declaring file; when the declaring file is
itself new, the test's module is the fix's code, and the test cannot be built
without it.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from pathlib import Path, PurePosixPath
from typing import Callable

from fixproof import select

Git = Callable[[list[str], Path], tuple[int, str]]


@dataclass
class Laid:
    """What [`lay`] did: the test files applied (by kind), the Rust ones whose
    module only the fix declares (`undeclared`), and lines worth printing."""

    files: dict[str, list[str]] = field(default_factory=dict)
    undeclared: list[str] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)


def changes(git: Git, root: Path, base: str, head: str) -> list[tuple[str, str]]:
    """`(status letter, path at head)` for each file `head` changes against `base`."""
    code, out = git(["diff", "--name-status", "-M", base, head], root)
    if code != 0:
        raise RuntimeError(f"git diff {base} {head} failed")
    found = []
    for line in out.splitlines():
        parts = line.split("\t")
        if len(parts) >= 2:
            found.append((parts[0][:1], parts[-1]))
    return found


def resolves_to(declaring: str, name: str, path: str) -> bool:
    """Whether a plain `mod <name>;` in the file at `declaring` names the file at
    `path`, by Rust's rules: beside a `mod.rs`, `lib.rs` or `main.rs` it is
    `<dir>/<name>.rs` or `<dir>/<name>/mod.rs`; beside any other `foo.rs` it is
    `<dir>/foo/<name>.rs` or `<dir>/foo/<name>/mod.rs`."""
    d = PurePosixPath(declaring)
    folder = d.parent if d.name in ("mod.rs", "lib.rs", "main.rs") else d.parent / d.stem
    return PurePosixPath(path) in (folder / f"{name}.rs", folder / name / "mod.rs")


def declaration(text: str, path: str, declaring: str) -> list[str] | None:
    """The `mod` line in `text`, the file at `declaring`, that declares the file at
    `path`, with the attribute lines above it, or `None`. A `mod` under a
    `#[path = "…"]` attribute is matched by that path's file name; a plain one by
    [`resolves_to`]."""
    lines = text.splitlines()
    base = PurePosixPath(path).name
    for i, line in enumerate(lines):
        mod = re.match(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;", line)
        if not mod:
            continue
        top = i
        while top > 0 and lines[top - 1].strip().startswith("#["):
            top -= 1
        attrs = lines[top:i]
        named = [a for a in attrs if "path" in a and '"' in a]
        if named:
            matched = any(a.split('"')[1].endswith(base) for a in named)
        else:
            matched = resolves_to(declaring, mod.group(1), path)
        if matched:
            return lines[top:i + 1]
    return None


def declare(git: Git, tree: Path, head: str, path: str, sources: list[str]) -> str | None:
    """Make the merge base's build reach the new Rust test file `path`.

    `sources` are the non-test `.rs` files the pull request changed: one of them
    holds the declaration. Returns `"declared"`, `"new"` (the declaring file does
    not exist on the merge base) or `None` (no declaration found)."""
    near = PurePosixPath(path).parent
    for src in sorted(sources, key=lambda s: len(PurePosixPath(s).parts)):
        if PurePosixPath(src).parent not in (near, near.parent):
            continue
        code, text = git(["show", f"{head}:{src}"], tree)
        lines = declaration(text, path, src) if code == 0 else None
        if not lines:
            continue
        target = tree / src
        if not target.exists():
            return "new"
        with target.open("a") as f:
            f.write("\n" + "\n".join(lines) + "\n")
        return "declared"
    return None


def lay(git: Git, tree: Path, base: str, head: str, found: list[tuple[str, str]]) -> Laid:
    """Lay `head`'s test files over the merge base checked out at `tree`."""
    laid = Laid()
    tests = [(s, p) for s, p in found if s != "D" and select.kind(p)]
    for _, path in tests:
        laid.files.setdefault(select.kind(path), []).append(path)
    if tests:
        code, _ = git(["checkout", head, "--", *[p for _, p in tests]], tree)
        if code != 0:
            raise RuntimeError("git checkout of the test files failed")
    sources = [p for s, p in found if s != "D" and p.endswith(".rs") and not select.kind(p)]
    for status, path in tests:
        if select.kind(path) != "rust" or status not in "AR":
            continue
        if git(["cat-file", "-e", f"{base}:{path}"], tree)[0] == 0:
            continue
        how = declare(git, tree, head, path, sources)
        if how == "declared":
            laid.notes.append(f"{path}: new; its `mod` line copied from the fix's code onto the merge base")
        elif how == "new":
            laid.undeclared.append(path)
            laid.notes.append(f"{path}: its module is new in the fix, so it cannot be built without the fix")
    return laid
