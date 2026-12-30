#!/usr/bin/env python3
"""Which tests of the root suite (`tests/`) a change to one of its files runs, for the gate plan.

The suite is one binary, so its files are modules of one tree, and a change to a file can
break its own tests and those of the files that use it, no other. `files` follows the
second from the sources: a path in the code (`crate::a::b::f`, `super::b`, a `use` with
braces or a `*`) that goes through the changed module, then through those files' own
modules, and on. A path is followed by its names alone, so one that only looks like it
counts too: more runs, never less.

A file that only declares modules and re-exports holds nothing a test can see but the
layout guard's walk. `None`: the change is used so widely (`WIDEST`) that naming its users
buys nothing, or a file's place does not say its module. Pure over the sources it is given.
"""

from __future__ import annotations

import re
from functools import lru_cache

import gate_readers
from gate_readers import Reader

ROOT_PACKAGE = "rusty"
LAYOUT = Reader("tests/layout.rs", ROOT_PACKAGE, "layout")
#: Files past which a helper's users are the whole suite: a filter this long is the limit
#: of what a plan's line and a reader take in.
WIDEST = 30
# What a file that only declares modules holds: a `#[path]` moves one, so it is no such file.
DECLARATION = re.compile(r"#!?\[(?!\s*path\b)[^\]]*\]|\b(?:pub(?:\([^)]*\))?\s+)?(?:mod\s+\w+|use\s[^;]*);")
CHAIN = re.compile(r"\w+(?:\s*::\s*(?:\w+|\*))+")
USE = re.compile(r"\buse\s+(?:::\s*)?([^;]*);")
UP = ("crate", "super", "self")


def declares_only(text: str) -> bool:
    return not DECLARATION.sub(" ", gate_readers.bare(text)).strip()


def expand(tree: str) -> list[str]:
    """The paths of a `use` tree, its braces opened: `a::{b, c::{d}}` → `a::b`, `a::c::d`."""
    head, brace, rest = tree.partition("{")
    if not brace:
        return [tree.strip()] if tree.strip() else []
    out, depth, item = [], 0, ""
    for c in rest[:rest.rfind("}")] + ",":
        depth += (c == "{") - (c == "}")
        if c == "," and depth == 0:
            out += [head.strip() + inner for inner in expand(item)]
            item = ""
        else:
            item += c
    return out


@lru_cache(maxsize=None)
def paths(text: str) -> tuple[tuple[tuple[str, ...], str], ...]:
    """Every path the source names, as its names, and what a `use … as` calls it."""
    source = gate_readers.bare(text)
    out = []
    for tree in USE.findall(source):
        for path in expand(tree):
            path, _, alias = path.partition(" as ")
            names = tuple(re.split(r"\s*::\s*", path.strip()))
            # `a::b::{self}` names the module `b`.
            out.append((names[:-1] if len(names) > 1 and names[-1] == "self" else names, alias.strip()))
    out += [(tuple(re.split(r"\s*::\s*", m[0])), "") for m in CHAIN.finditer(USE.sub(" ", source))]
    return tuple(dict.fromkeys(out))


def uses(text: str, here: tuple[str, ...], module: tuple[str, ...]) -> bool:
    """Whether the source of module `here` names `module` or something in it."""
    parent = module[:-1]
    for names, alias in paths(text):
        rooted = names[0] == "crate"
        inner = names[1:] if rooted else tuple(n for n in names if n not in UP)
        if rooted and (inner[:len(module)] == module or inner == (*parent, "*")
                       or alias and inner == parent[:len(inner)]):
            return True
        for end in range(1, len(inner) + 1) if not rooted else ():
            tail = inner[:end]
            above = module[:-end]
            # One name alone is looked up in the modules around `here`; two or more may
            # start at any module a `use` brought in.
            if tail == module[-end:] and (end > 1 or here[:len(above)] == above):
                return True
        if not rooted and inner[-1:] == ("*",) and inner[:-1] and inner[:-1] == parent[-len(inner[:-1]):]:
            return True
        if alias and not rooted and inner and inner[-1] in parent:
            return True
    return False


def files(path: str, sources: dict[str, str]) -> dict[str, str] | None:
    """The suite's files whose tests a change to `path` can break, each with its module."""
    suite = {f: t for f, t in sources.items() if f.startswith("tests/") and f != "tests/main.rs"}
    module = {f: gate_readers.module_of(f, "", sources) for f in {*suite, path}}
    if None in module.values():
        return None
    todo, out = [path], {}
    while todo:
        file = todo.pop()
        out[file] = module[file]
        if len(out) > WIDEST:
            return None
        target = tuple(module[file].split("::"))
        for f, text in suite.items():
            below = f"{module[f]}::".startswith(f"{module[file]}::")  # its tests run with `file`'s
            if f not in out and f not in todo and not below and uses(text, tuple(module[f].split("::")), target):
                if not declares_only(text) or re.search(r"\buse\s", gate_readers.bare(text)):
                    todo.append(f)
    return out


def readers(path: str, sources: dict[str, str]) -> list[Reader] | None:
    """What a change to `path`, a `.rs` under `tests/`, runs; `None`: the whole suite."""
    guard = [LAYOUT] if LAYOUT.file in sources else []
    if declares_only(sources.get(path, "")):  # a deleted file too: what used it no longer compiles
        return guard
    found = files(path, sources)
    if found is None:
        return None
    return [Reader(f, ROOT_PACKAGE, module) for f, module in sorted(found.items())] + guard
