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
without it. A new module that holds no test proves nothing that way.

A helper ([`picked.can_prove`] says no) that does not build there is taken back
out ([`take_back`]), so it does not keep the tests from running.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path, PurePosixPath
from typing import Callable

from fixproof import picked
from fixproof.declared import declares, mods

Git = Callable[[list[str], Path], tuple[int, str]]


@dataclass
class Laid:
    """What [`lay`] did: the test files applied (by kind), the Rust ones whose
    module only the fix declares and that holds a test (`undeclared`), and lines
    worth printing."""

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


def declaration(text: str, path: str, declaring: str) -> list[str] | None:
    """The `mod` line in `text`, the file at `declaring`, that declares the file at
    `path`, with the attribute lines above it, or `None` ([`declares`])."""
    for name, lines in mods(text):
        if declares(declaring, name, lines[:-1], path):
            return lines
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


def take_back(git: Git, tree: Path, base: str, head: str, path: str, laid: list[str]) -> None:
    """Undo the laid helper at `path`: the merge base's copy, or an empty file for
    a new one, so a `mod` naming it still finds it. The `mod` lines by which it
    declares other `laid` files are kept, or their tests would not be built."""
    target = tree / path
    if git(["cat-file", "-e", f"{base}:{path}"], tree)[0] != 0:
        target.write_text("")
    elif git(["checkout", base, "--", path], tree)[0] != 0:
        raise RuntimeError(f"git checkout of {path} at the merge base failed")
    code, text = git(["show", f"{head}:{path}"], tree)
    for child in laid if code == 0 else []:
        lines = declaration(text, child, path)
        if lines and not declaration(target.read_text(errors="replace"), child, path):
            with target.open("a") as f:
                f.write("\n" + "\n".join(lines) + "\n")


def lay(git: Git, tree: Path, base: str, head: str, found: list[tuple[str, str]]) -> Laid:
    """Lay `head`'s test files over the merge base checked out at `tree`."""
    laid = Laid()
    kinds = picked.test_files(git, tree, head, found)
    tests = [(s, p) for s, p in found if p in kinds]
    for _, path in tests:
        laid.files.setdefault(kinds[path], []).append(path)
    if tests:
        code, _ = git(["checkout", head, "--", *[p for _, p in tests]], tree)
        if code != 0:
            raise RuntimeError("git checkout of the test files failed")
    sources = [p for s, p in found if s != "D" and p.endswith(".rs") and p not in kinds]
    for status, path in tests:
        if kinds[path] != "rust" or status not in "AR":
            continue
        if git(["cat-file", "-e", f"{base}:{path}"], tree)[0] == 0:
            continue
        how = declare(git, tree, head, path, sources)
        if how == "declared":
            laid.notes.append(f"{path}: new; its `mod` line copied from the fix's code onto the merge base")
        elif how == "new":
            if picked.holds_test(tree, path, kinds):
                laid.undeclared.append(path)
            laid.notes.append(f"{path}: its module is new in the fix, so it cannot be built without the fix")
    return laid
