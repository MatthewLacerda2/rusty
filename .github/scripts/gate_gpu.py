#!/usr/bin/env python3
"""Which crates the root package's GPU tests reach, found in the sources, for CI's plan (`gate_plan.py`).

`tests/gpu/` drives far more than the renderer: the harness, the bakes, the authoring
calls, the editor's capture, and every test game. So the crates whose change runs it are
**found, not listed** (`reached`). The crates that hold it are those named by:

- the files that hold a root GPU test, and the shared helpers under `tests/` they use
  (`crate::play`), followed on;
- the engine binaries those start (`engine_bin!("game")`, `CARGO_BIN_EXE_play`), read
  from `src/`: a test game is run by the `game` binary.

A name is `rusty::<module>` through `src/lib.rs`'s re-exports, `rusty_<crate>`, or an item
`src/lib.rs` itself defines (`rusty::init`), which stands for what that file's own code
names. A named crate brings every crate it is built from: a game's scripts call the
whole Lua API, and no Rust file under `tests/` says which of it. A name this cannot
follow (`rusty::*`, a helper or a binary that is not found, no GPU test at all) answers
`None`, and the plan then runs the tests. Pure over the sources it is given.
"""

from __future__ import annotations

import re
from functools import lru_cache

import gate_readers

LIB = "src/lib.rs"
EXPORT = re.compile(r"\bpub\s+use\s+(rusty_\w+)\s+as\s+(\w+)\s*;")
CRATE = re.compile(r"\brusty_\w+")
BINARY = re.compile(r'\bengine_bin!\s*\(\s*([^)]*?)\s*\)|"CARGO_BIN_EXE_([^"]*)"')
MOVED = re.compile(r"\brusty\s+as\b|\bextern\s+crate\s+rusty\b|\buse\s+(?:::)?rusty\s*;")


def named(source: str, root: str) -> set[str] | None:
    """The first name after each `root::` of `source`, those of a `{…}` group each;
    `None` when one is no plain name (`root::*`)."""
    out: set[str] = set()
    for at in re.finditer(rf"(?<![\w$])(?:{root})\s*::\s*", source):
        rest = source[at.end():]
        if not rest.startswith("{"):
            first = [rest]
        else:
            first, depth, start = [], 0, 1
            for i, c in enumerate(rest):
                depth += (c == "{") - (c == "}")
                if (c == "," and depth == 1) or depth == 0:
                    first.append(rest[start:i])
                    start = i + 1
                if depth == 0:
                    break
        for item in filter(None, map(str.strip, first)):
            word = re.match(r"\w+", item)
            if word is None:
                return None
            out.add(word[0])
    return out


@lru_cache(maxsize=None)
def bare(text: str) -> str:
    """The source with comments blanked and every string emptied: names in code alone."""
    return gate_readers.TOKEN.sub(lambda m: '""' if m["string"] else " ", text)


def helper_files(name: str, sources: dict[str, str]) -> list[str]:
    """The files of the root suite's top module `name`."""
    return [f for f in sources if f == f"tests/{name}.rs" or f.startswith(f"tests/{name}/")]


def binary_files(name: str, sources: dict[str, str]) -> list[str]:
    """The files of the binary `name`: `src/bin/<name>.rs` and its folder, or `src/main.rs`."""
    if name == "rusty":
        return ["src/main.rs"] if "src/main.rs" in sources else []
    stem = f"src/bin/{name.replace('-', '_')}"
    return [f for f in sources if f == f"{stem}.rs" or f.startswith(f"{stem}/")]


def seeds(sources: dict[str, str]) -> list[str]:
    """The root suite's files that hold a GPU test (`tests/main.rs` only declares them)."""
    return [f for f, text in sources.items() if f.startswith("tests/") and f != "tests/main.rs"
            and (f.startswith("tests/gpu/") or gate_readers.GPU_TEST.search(bare(text)))]


def names(sources: dict[str, str], crates: set[str]) -> set[str] | None:
    """The crates (of `crates`) the root's GPU tests name; `None`: one could not be followed."""
    by_ident = {c.replace("-", "_"): c for c in crates}
    lib = bare(sources.get(LIB, ""))
    exports = {alias: ident for ident, alias in EXPORT.findall(lib)}
    own = EXPORT.sub(" ", lib)  # what `rusty::init` and its like name
    beside = {ident for alias, ident in exports.items() if re.search(rf"\b{alias}\s*::", own)}
    todo, seen, found = seeds(sources), set(), set()
    while todo:
        file = todo.pop()
        if file in seen:
            continue
        seen.add(file)
        source = bare(sources[file])
        used, helpers = named(source, "rusty"), named(source, "crate") if file.startswith("tests/") else set()
        if used is None or helpers is None or MOVED.search(source):
            return None
        for name in used:
            found |= {exports[name]} if name in exports else beside
            if name not in exports and not re.search(rf"\b(?:fn|mod|struct|enum|const|static|type|trait)\s+{name}\b", own):
                return None
        found |= {i for i in CRATE.findall(source) if i in by_ident}
        for name in helpers:
            files = helper_files(name, sources)
            if not files:
                return None
            todo += files
        if file.startswith("tests/") and file != "tests/spawn.rs":  # it defines `engine_bin!`
            for macro, literal in BINARY.findall(gate_readers.code(sources[file])):
                files = binary_files(literal or macro.strip('"'), sources)
                if not files:
                    return None
                todo += files
    return {by_ident[i] for i in found if i in by_ident}


def reached(sources: dict[str, str], uses: dict) -> set[str] | None:
    """The crates whose change can break the root's GPU tests: the ones they name, and
    all those are built from (`uses`, `gate_plan.Uses` by crate). `None`: unknown."""
    out = names(sources, set(uses))
    while out and (more := {d for name in out for d in uses[name].build} - out):
        out |= more
    return out or None
