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

The same sources say whether a change to the root package's `tests/` can reach its GPU
tests (`skips_gpu`); `gate_gpu.py` says which crates those reach. Pure over the sources it is given, so the tests need no cargo.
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
PATH_ATTRIBUTE = re.compile(r'#\[path\s*=\s*"([^"]+)"\]')
GPU_TEST = re.compile(r"\bfn\s+gpu_|\bmod\s+gpu")


@dataclass(frozen=True)
class Reader:
    file: str
    crate: str
    module: str | None  # the tests to run, `a::b`; `None` runs the whole crate
    helper: bool = False  # test code holding no test: nothing says which tests use it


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


def module_of(path: str, directory: str, sources: dict[str, str]) -> str | None:
    """The module path nextest names `path`'s tests by; `None` when its place does not say."""
    inside = path[len(directory) + 1 if directory else 0:]
    top, _, rest = inside.partition("/")
    base = f"{directory}/" if directory else ""
    if any(posixpath.normpath(posixpath.join(posixpath.dirname(file), moved)) == path
           for file, text in sources.items() for moved in PATH_ATTRIBUTE.findall(text)):
        return None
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
    out = []
    last = (path.rsplit("/", 1)[0] if "*" in glob else path).rsplit("/", 1)[-1]
    for file, text in sorted(sources.items()):
        if last not in text:  # no literal can name it: spare the tokenising
            continue
        source = code(text)
        found = mentions(source, path, glob)
        if not found:
            continue
        directory = member_of(file, members)
        block = TEST_MOD.search(source)
        test_code = is_test_file(file) or (block is not None and min(found) > block.start())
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


def skips_gpu(changed: list[str], sources: dict[str, str]) -> bool:
    """Whether the root package's GPU tests are out of reach of its changed files: each
    is a test module of its own under `tests/` that holds no GPU test and that no file
    holding one names."""
    tops = set()
    for path in changed:
        parts = path.split("/")
        if parts[0] != "tests" or len(parts) < 2 or not path.endswith(".rs"):
            return False
        top = parts[1].removesuffix(".rs")
        if top in ("gpu", "main") or GPU_TEST.search(sources.get(path, "")):
            return False
        tops.add(top)
    for top in tops:
        uses = re.compile(rf"\b(?:crate|super)::(?:{top}\b|\{{[^;]*\b{top}\b)")
        own = (f"tests/{top}.rs", f"tests/{top}/")
        for file, text in sources.items():
            if not file.startswith("tests/") or file.startswith(own) or file == "tests/main.rs":
                continue
            if (file.startswith("tests/gpu/") or GPU_TEST.search(text)) and uses.search(code(text)):
                return False
    return bool(tops)
