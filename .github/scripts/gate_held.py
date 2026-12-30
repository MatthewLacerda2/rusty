#!/usr/bin/env python3
"""The tests that reach a content file through the code that holds it, for `gate_content.py`.

A production file that embeds a script, or keeps its path, is not who tests it: the tests
call what seeds it. So the file is followed from the `const` or `static` that holds it, or
the function that does, to the functions that use that constant, and the tests that name any
of them run. One step: who names a seeder's caller is not followed (the harness seeds a
project, so every scenario would run; a script those run is found by `Scene.GetScript`).
Pure over the sources it is given.
"""

from __future__ import annotations

import re

import gate_modules
import gate_names
import gate_readers
from gate_readers import Reader

HOLDER = re.compile(r"\b(?:const|static)\s+([A-Z_]\w*)\s*:|\bfn\s+(\w+)")


def holder(source: str, at: int) -> re.Match | None:
    """The last constant or function declared before `at`."""
    return max(HOLDER.finditer(source, 0, at), key=re.Match.start, default=None)


def held(file: str, at: list[int], names: gate_names.Names) -> set[tuple[str, str]]:
    """(file, name) of what holds `file`'s literals at `at`, and the functions that use a
    constant among them."""
    source = gate_readers.code(names.sources[file])
    out, constants = set(), set()
    for found in filter(None, (holder(source, position) for position in at)):
        out.add((file, found[1] or found[2]))
        constants |= {found[1]} - {None}
    for constant in constants:
        for other, text in names.sources.items():
            if gate_readers.is_test_file(other) or not gate_names.says(constant, text):
                continue
            bare = gate_readers.bare(text)
            users = (holder(bare, use.start()) for use in re.finditer(rf"\b{constant}\b", bare))
            out |= {(other, found[2]) for found in users if found and found[2]}
    return out


def named(file: str, name: str, text: str, names: gate_names.Names) -> bool:
    """Whether the source names `name` of `file`: alone when no other file defines it, else
    through its module."""
    if names.count[name] <= 1:
        return gate_names.says(name, text)
    path = file.removesuffix("/mod.rs").removesuffix(".rs").rsplit("/", 1)[-1]
    return name in text and re.search(rf"\b{path}::{name}\b", gate_readers.bare(text)) is not None


def tests(file: str, at: list[int], names: gate_names.Names) -> list[Reader] | None:
    """The tests that name what holds `file`'s literals at `at`; `None`, a test helper too
    widely used to follow does."""
    out: list[Reader] = []
    for where, name in sorted(held(file, at, names)):
        for other, text in sorted(names.sources.items()):
            if other.startswith("tests/") or gate_readers.is_test_file(other):
                if not named(where, name, text, names):
                    continue
                if (found := gate_modules.of_namer(other, names)) is None:
                    return None
                out += found
    return out
