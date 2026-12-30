#!/usr/bin/env python3
"""Which tests read a changed file, found in the sources, for the gate plan (`gate_plan.py`).

Markdown that code reads (`ci.yml`'s `code` filter) is read by a few tests, so a
change to it runs those, not every suite. The readers are **found, not listed**: the
`.rs` files of the workspace whose string literals (comments aside, a
`.join("a").join("b")` chain read as `a/b`) name the changed path. A literal naming
the folder of a globbed path (`docs/api`) reads every page of it; one naming a page
reads that page alone. What a reader runs:

- test code, or a module whose literal sits in its `#[cfg(test)]` block: that
  module's tests;
- production code, or a reader the module's path cannot be read from: its whole crate,
  and the test modules under a `tests/` that name it (`completeness::`);
- test code with no test in it (a shared helper): every gate, since any test may use it.

**A test that reads no file of what it checks** (a list or a serde shape of another
crate's types) names no path a search could find, so it says what it guards, in its own
source: `//! guards: crates/components/src/, crates/scene/src/` (folders or files, by
path prefix; several lines add up). A changed `.rs` under one runs that test's module
(`guarding`), and `unguarded` refuses a path that does not exist. A new field on a
component once turned a ready pull request red in the merge queue, the scene format
test never having run on the coder's side (#3156).

Pure over the sources it is given, so the tests need no cargo.
"""

from __future__ import annotations

import posixpath
import re
from dataclasses import dataclass
from functools import lru_cache
from pathlib import Path

TOKEN = re.compile(r"""(?P<comment>//[^\n]*|/\*.*?\*/)"""
                   r"""|(?P<string>b?r(?P<hash>#*)".*?"(?P=hash)|b?"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])')""", re.S)
JOINED = re.compile(r'"\s*,?\s*\)\s*\.join\(\s*"')
TEST_MOD = re.compile(r"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{")
HAS_TEST = re.compile(r"#\[(?:\w+::)?test\]|\bproptest!|#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*mod\s")
PATH_ATTRIBUTE = re.compile(r'#\[path\s*=\s*"([^"]+)"\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;')
GPU_TEST = re.compile(r"\bfn\s+gpu_|\bmod\s+gpu")
GUARDS = re.compile(r"^//![ \t]*guards:(.*)$", re.M)


@dataclass(frozen=True)
class Reader:
    file: str
    crate: str
    module: str | None  # the tests to run, `a::b`; `None` runs the whole crate
    helper: bool = False  # test code holding no test: nothing says which tests use it
    guards: bool = False  # picked by its `//! guards:` line


def load(root: Path, members: dict[str, str]) -> dict[str, str]:
    """Every member's `src/` and `tests/` sources, path → text."""
    out = {}
    for directory in members:
        for top in ("src", "tests"):
            for file in sorted((root / directory / top).rglob("*.rs")):
                out[file.relative_to(root).as_posix()] = file.read_text(errors="replace")
    return out


@lru_cache(maxsize=None)
def code(text: str) -> str:
    """The source with its comments blanked and its `join` chains run together."""
    bare = TOKEN.sub(lambda m: " " if m["comment"] else m[0], text)
    return JOINED.sub("/", bare)


@lru_cache(maxsize=None)
def bare(text: str) -> str:
    """The source with comments blanked and every string emptied: names in code alone."""
    return TOKEN.sub(lambda m: '""' if m["string"] else " ", text)


@lru_cache(maxsize=None)
def literals(source: str) -> tuple[tuple[int, str], ...]:
    """Each string literal of `source` (as `code` gives it) and where it starts."""
    return tuple((m.start(), m["string"]) for m in TOKEN.finditer(source) if m["string"])


def mentions(source: str, path: str, glob: str) -> list[int]:
    """Where in `source` (as `code` gives it) a string literal names `path`, which
    `ci.yml`'s `glob` counts as code."""
    folder = path.rsplit("/", 1)[0]
    if "*" in glob:  # a folder of pages: the page, or the folder with no page named after it
        named = [re.escape(path), re.escape(folder) + r"(?![\w-])(?!/[\w-]+\.md)"]
    else:  # one file: its path, or its name (an `include_str!` relative to the reader)
        named = [r"(?<![\w-])" + re.escape(path.rsplit("/", 1)[-1])]
    pattern = re.compile("|".join(named))
    return [at for at, text in literals(source) if pattern.search(text)]


def is_test_file(path: str) -> bool:
    name = path.rsplit("/", 1)[-1]
    return "/tests/" in f"/{path}" or name == "tests.rs" or name.endswith("_tests.rs")


@lru_cache(maxsize=None)
def moves(text: str) -> tuple[tuple[str, str], ...]:
    """The files the source's `#[path]`s place, relative to it, and the names it gives them."""
    return tuple(PATH_ATTRIBUTE.findall(text)) if "#[path" in text else ()


_PLACED: tuple[dict[str, str], dict[str, list[tuple[str, str]]]] = ({}, {})


def placed(sources: dict[str, str]) -> dict[str, list[tuple[str, str]]]:
    """Each file a `#[path]` places: who declares it, and by what name. Kept for the last
    sources asked about, a plan asking for hundreds of files of the same ones."""
    global _PLACED
    if _PLACED[0] is not sources:
        out: dict[str, list[tuple[str, str]]] = {}
        for file, text in sources.items():
            for to, name in moves(text):
                at = posixpath.normpath(posixpath.join(posixpath.dirname(file), to))
                out.setdefault(at, []).append((file, name))
        _PLACED = (sources, out)
    return _PLACED[1]


def module_of(path: str, directory: str, sources: dict[str, str]) -> str | None:
    """The module path nextest names `path`'s tests by; `None` when its place does not say."""
    inside = path[len(directory) + 1 if directory else 0:]
    top, _, rest = inside.partition("/")
    base = f"{directory}/" if directory else ""
    moved = placed(sources).get(path)
    if moved:  # named by who declares it, when one file does and its own place says
        (file, name), *more = moved
        if more or not file.startswith(base):
            return None
        if file == f"{base}src/lib.rs":
            return name
        above = module_of(file, directory, sources)
        return f"{above}::{name}" if above else None
    parts = rest.removesuffix(".rs").split("/")
    if top == "src":
        if parts[0] == "bin" or parts in (["lib"], ["main"]):
            return None
    elif top == "tests":
        if len(parts) > 1 and f"{base}tests/{parts[0]}/main.rs" in sources:
            parts = parts[1:]  # `tests/<binary>/`: the binary's name is no module
        elif f"{base}tests/main.rs" not in sources:
            return None
    else:
        return None
    if parts[-1] == "mod":
        parts = parts[:-1]
    return None if not parts or parts == ["main"] else "::".join(parts)


def holds_tests(path: str, sources: dict[str, str]) -> bool:
    under = path.removesuffix("/mod.rs") if path.endswith("/mod.rs") else path.removesuffix(".rs")
    return any(HAS_TEST.search(text) for file, text in sources.items()
               if file == path or file.startswith(under + "/"))


def readers(path: str, glob: str, members: dict[str, str], sources: dict[str, str]) -> list[Reader]:
    """Each source that reads `path`, and what it runs."""
    last = (path.rsplit("/", 1)[0] if "*" in glob else path).rsplit("/", 1)[-1]
    # No literal of a source without `last` can name it: spare the tokenising.
    return found(lambda source: mentions(source, path, glob), members, sources, lambda file: last in sources[file])


def found(reads, members: dict[str, str], sources: dict[str, str], asked=lambda file: True) -> list[Reader]:
    """Each source `asked` keeps where `reads` (a source as `code` gives it → where in it)
    finds something, and what it runs."""
    out = []
    for file in sorted(filter(asked, sources)):
        source = code(sources[file])
        at = reads(source)
        if not at:
            continue
        directory = member_of(file, members)
        block = TEST_MOD.search(source)
        test_code = is_test_file(file) or (block is not None and min(at) > block.start())
        if test_code and not holds_tests(file, sources):
            out.append(Reader(file, members[directory], None, helper=True))
        elif test_code:
            out.append(Reader(file, members[directory], module_of(file, directory, sources)))
        else:
            out += [Reader(file, members[directory], None), *importers(file, members, sources)]
    return list(dict.fromkeys(out))


def member_of(file: str, members: dict[str, str]) -> str:
    """The member directory holding `file`, deepest first."""
    return max((d for d in members if not d or file.startswith(d + "/")), key=len)


def importers(reader: str, members: dict[str, str], sources: dict[str, str]) -> list[Reader]:
    """The test modules under a member's `tests/` that name `reader`'s module: what
    checks a file that production code reads for them."""
    name = reader.removesuffix("/mod.rs").removesuffix(".rs").rsplit("/", 1)[-1]
    used = re.compile(rf"\b{re.escape(name)}::")
    out = []
    for file, text in sorted(sources.items()):
        directory = member_of(file, members)
        inside = file[len(directory) + 1 if directory else 0:]
        if inside.startswith("tests/") and used.search(code(text)) and holds_tests(file, sources):
            out.append(Reader(file, members[directory], module_of(file, directory, sources)))
    return out


def guarded(text: str) -> list[str]:
    """The paths the source's `//! guards:` lines name."""
    return [p.strip() for line in GUARDS.findall(text) for p in line.split(",") if p.strip()]


def guard_lines(sources: dict[str, str]) -> list[tuple[str, list[str]]]:
    """Each test of the root package that guards paths, and those paths."""
    return [(f, paths) for f, text in sorted(sources.items())
            if f.startswith("tests/") and (paths := guarded(text))]


def guarding(path: str, sources: dict[str, str]) -> list[Reader]:
    """The root package's tests that guard `path`, each run by its module."""
    return [Reader(f, "rusty", module_of(f, "", sources), guards=True) for f, paths in guard_lines(sources)
            if any(path == p or path.startswith(p.rstrip("/") + "/") for p in paths)]


def unguarded(root: Path, sources: dict[str, str]) -> list[str]:
    """What is wrong with the `//! guards:` lines, one message each."""
    out = []
    for file, paths in guard_lines(sources):
        out += [f"{file} guards `{p}`, which does not exist: name the folder or file that holds what it checks"
                for p in paths if not (root / p).exists()]
        if module_of(file, "", sources) is None or not holds_tests(file, sources):
            out.append(f"{file} has a `guards:` line and no test module to run: move the line to the test's file")
    return out
