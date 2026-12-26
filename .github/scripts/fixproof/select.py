"""Which of a pull request's files are tests, and which tests they add or change.

The check runs these, and only these, on the merge base (`fixproof/__init__.py`).
A test file is one that holds tests alone, so it can be laid over the merge base
without the fix:

- **Rust:** a `<x>_tests.rs` sibling, a `tests.rs`, any `.rs` under a `tests/`
  directory (the root's integration binary and a crate's own `tests/` folders),
  or a file of any name that only tests build (`declared.test_only`), `tools/lint`'s
  included: it runs in the workspace that builds it (`runs.workspace_of`).
  A `#[cfg(test)] mod tests { .. }` inside a source file is part of the fix's file,
  so it cannot be applied apart from it: the verdict names the file.
- **Python:** a `.py` under `.github/scripts/tests/` or `tools/launcher/tests/`,
  the two trees `make scripts` runs.
- **Lua:** a `.lua` under `tests/`, reached through the Rust tests under `tests/`
  that name its file.

A test is *changed* when a line the diff adds or removes falls inside it, its
attributes included. A test file whose changes touch no test (a helper, a
fixture, imports) stands for every test in it: the helper is what they share.
"""

from __future__ import annotations

import ast
import re
from pathlib import PurePosixPath

from fixproof.declared import OUTER_CFG, needs_test

#: The Python test trees, each with the directory `unittest` imports it from
#: (the `--top-level-directory` of `make scripts`).
PY_ROOTS = {".github/scripts/tests/": ".github/scripts", "tools/launcher/tests/": "tools/launcher"}

HUNK = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@", re.M)
INLINE_MOD = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{")
RUST_FN = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+(\w+)")
#: An attribute that makes the `fn` under it a test: `#[test]`, `#[tokio::test]`,
#: `#[rstest]`, `#[test_case(..)]`.
TEST_ATTR = re.compile(r"^\s*#\[(?:\w+::)*(?:test|rstest|test_case)\b")
ATTR_OR_DOC = re.compile(r"^\s*(?:#\[|///|//)")


def kind(path: str) -> str | None:
    """`rust`, `python` or `lua` for a file its path makes a test file, `None` for
    anything else (`picked.test_files` also reads how a Rust file is declared)."""
    p = PurePosixPath(path)
    if p.suffix == ".rs" and (p.name.endswith("_tests.rs") or p.name == "tests.rs" or "tests" in p.parts[:-1]):
        return "rust"
    if p.suffix == ".py" and any(path.startswith(root) for root in PY_ROOTS):
        return "python"
    if p.suffix == ".lua" and p.parts[0] == "tests":
        return "lua"
    return None


def touched(diff: str) -> set[int]:
    """The head's line numbers a `git diff -U0` of one file touches.

    An added range counts each of its lines; a pure removal (`+c,0`) counts the
    line after it, so a deleted assertion still marks the test it was in.
    """
    lines: set[int] = set()
    for match in HUNK.finditer(diff):
        start, count = int(match.group(1)), int(match.group(2) or "1")
        lines |= set(range(start, start + count)) if count else {start + 1, max(start, 1)}
    return lines


def _closing(lines: list[str], at: int) -> int:
    """The index of the line where the item opened at `at` closes its braces.

    A brace inside a string, a char literal or a `//` comment is not counted.
    Unbalanced to the end of the file: the last line.
    """
    depth, opened = 0, False
    for i in range(at, len(lines)):
        text = re.sub(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])\'|//.*', "", lines[i])
        for ch in text:
            if ch == "{":
                depth, opened = depth + 1, True
            elif ch == "}":
                depth -= 1
                if opened and depth == 0:
                    return i
        if not opened and text.rstrip().endswith(";"):
            return i
    return len(lines) - 1


def inline_spans(text: str) -> list[tuple[int, int]]:
    """The first and last line (1-based) of each inline test module and test `fn`
    of a source file."""
    lines = text.splitlines()
    spans = [(first, last) for _, first, last in rust_spans(text)]
    for i, line in enumerate(lines):
        cfg = OUTER_CFG.match(line)
        if not (cfg and needs_test(cfg.group(1))):
            continue
        at = i + 1
        while at < len(lines) and ATTR_OR_DOC.match(lines[at]):
            at += 1
        if at < len(lines) and INLINE_MOD.match(lines[at]):
            spans.append((i + 1, _closing(lines, at) + 1))
    return spans


def rust_spans(text: str) -> list[tuple[str, int, int]]:
    """Each test `fn` of a Rust file: its name and its first and last line (1-based),
    the attributes and doc comments above it included."""
    lines = text.splitlines()
    spans = []
    for i, line in enumerate(lines):
        fn = RUST_FN.match(line)
        if not fn:
            continue
        top, is_test = i, False
        while top > 0 and ATTR_OR_DOC.match(lines[top - 1]):
            top -= 1
            is_test |= bool(TEST_ATTR.match(lines[top]))
        if is_test:
            spans.append((fn.group(1), top + 1, _closing(lines, i) + 1))
    return spans


def _hit(spans: list[tuple[str, int, int]], lines: set[int] | None) -> list[str]:
    if lines is None:
        return [name for name, _, _ in spans]
    hit = [name for name, first, last in spans if any(first <= n <= last for n in lines)]
    return hit or [name for name, _, _ in spans]


def rust_tests(text: str, lines: set[int] | None) -> list[str]:
    """The test names a Rust test file's touched `lines` fall in (`None`: a new
    file, every test); none hit, every test in the file."""
    return sorted(set(_hit(rust_spans(text), lines)))


def python_module(path: str) -> tuple[str, str]:
    """`(directory unittest runs from, dotted module)` for a Python test file."""
    for root, top in PY_ROOTS.items():
        if path.startswith(root):
            rel = PurePosixPath(path).relative_to(top).with_suffix("")
            return top, ".".join(rel.parts)
    raise ValueError(f"{path} is not under a Python test tree")


def python_tests(path: str, text: str, lines: set[int] | None) -> list[str]:
    """The `unittest` ids (`module.Class.test_x`) of a Python test file's tests that
    `lines` touch (`None`: every test); none hit, every test in the file. A file
    that does not parse stands for its module, whose import then fails."""
    module = python_module(path)[1]
    try:
        tree = ast.parse(text)
    except SyntaxError:
        return [module]
    spans = []
    for cls in (n for n in tree.body if isinstance(n, ast.ClassDef)):
        for fn in cls.body:
            if isinstance(fn, (ast.FunctionDef, ast.AsyncFunctionDef)) and fn.name.startswith("test"):
                first = min([fn.lineno] + [d.lineno for d in fn.decorator_list])
                spans.append((f"{module}.{cls.name}.{fn.name}", first, fn.end_lineno or fn.lineno))
    return sorted(set(_hit(spans, lines)))


def lua_tests(lua_path: str, sources: dict[str, str]) -> list[str]:
    """The Rust tests among `sources` (path to text, the `tests/` tree) whose body
    names the Lua file, by its path under `tests/` or its file name."""
    names = {PurePosixPath(lua_path).name, str(PurePosixPath(lua_path).relative_to("tests"))}
    found = set()
    for text in sources.values():
        if not any(n in text for n in names):
            continue
        lines = text.splitlines()
        for name, first, last in rust_spans(text):
            if any(n in line for line in lines[first - 1:last] for n in names):
                found.add(name)
    return sorted(found)
