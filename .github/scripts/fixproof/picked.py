"""A pull request's test files, and the tests they add or change.

Read from git and the head's text, so nothing here checks out, builds or runs:
the check ([`fix_proof.prove`]) and the early word of `make gates` ([`early`]) ask
the same questions and get the same answers.
"""

from __future__ import annotations

from pathlib import Path
from typing import Callable

from fixproof import declared, runs, select

Git = Callable[[list[str], Path], tuple[int, str]]


def test_files(git: Git, root: Path, head: str, found: list[tuple[str, str]]) -> dict[str, str]:
    """`{path: kind}` for the test files among `found` (`(status, path)`): by name
    ([`select.kind`]), or a Rust file only tests build ([`declared.test_only`])."""
    cache: dict[str, str | None] = {}

    def read(path: str) -> str | None:
        if path not in cache:
            code, text = git(["show", f"{head}:{path}"], root)
            cache[path] = text if code == 0 else None
        return cache[path]

    pathed: dict[str, list[str]] | None = None
    kinds = {}
    for status, path in found:
        if status == "D":
            continue
        kind = select.kind(path)
        if kind is None and path.endswith(".rs"):
            if pathed is None:
                pathed = _pathed(git, root, head)
            kind = "rust" if declared.test_only(read, path, pathed) else None
        if kind:
            kinds[path] = kind
    return kinds


def _pathed(git: Git, root: Path, head: str) -> dict[str, list[str]]:
    """By file name, the files at `head` whose `path = "…"` attribute names it."""
    named: dict[str, list[str]] = {}
    out = git(["grep", "-E", r'path = "[^"]+\.rs"', head, "--", "*.rs"], root)[1]
    for line in out.splitlines():
        parts = line.split(":", 2)
        for value in declared.PATH.findall(parts[2]) if len(parts) == 3 else []:
            named.setdefault(value.rsplit("/", 1)[-1], []).append(parts[1])
    return named


def _touched(git: Git, at: Path, base: str, head: str, path: str) -> set[int] | None:
    """The head's lines of `path` the diff touches; `None` for a new file."""
    if git(["cat-file", "-e", f"{base}:{path}"], at)[0] != 0:
        return None
    return select.touched(git(["diff", "-U0", base, head, "--", path], at)[1])


def inline_tests(git: Git, at: Path, base: str, head: str, found: list[tuple[str, str]],
                 kinds: dict[str, str]) -> list[str]:
    """The source files whose inline tests the diff changes. Their test cannot be
    laid over the merge base without the fix that shares the file."""
    named = []
    for status, path in found:
        if status == "D" or path in kinds or not path.endswith(".rs"):
            continue
        code, text = git(["show", f"{head}:{path}"], at)
        spans = select.inline_spans(text) if code == 0 else []
        if not spans:
            continue
        lines = _touched(git, at, base, head, path)
        if lines is None or any(first <= n <= last for first, last in spans for n in lines):
            named.append(path)
    return named


def selection(git: Git, at: Path, base: str, head: str, files: dict[str, list[str]],
              undeclared: list[str]) -> tuple[dict[str, set[str]], dict[str, list[str]]]:
    """The Rust test names by the cargo workspace that builds them (`""`: the
    engine's), and the Python ids by the directory they run from. `at` is a tree
    holding the test `files` (by kind) as the head has them."""
    rust: dict[str, set[str]] = {}
    python: dict[str, list[str]] = {}
    lua_sources = {str(p.relative_to(at)): p.read_text(errors="replace") for p in (at / "tests").rglob("*.rs")}
    for kind, paths in files.items():
        for path in paths:
            if kind == "lua":
                rust.setdefault("", set()).update(select.lua_tests(path, lua_sources))
                continue
            lines = _touched(git, at, base, head, path)
            text = (at / path).read_text(errors="replace")
            if kind == "rust" and path not in undeclared:
                rust.setdefault(runs.workspace_of(at, path), set()).update(select.rust_tests(text, lines))
            elif kind == "python":
                python.setdefault(select.python_module(path)[0], []).extend(select.python_tests(path, text, lines))
    return {w: names for w, names in rust.items() if names}, python
