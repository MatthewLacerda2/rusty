#!/usr/bin/env python3
"""Which tests a changed shader runs, for the gate plan (`gate_plan.py`, #3266).

A `.wgsl` under `engine/shaders/` is built into pipelines by the Rust that names its file
(`registry.load(device, "postfx/ssil.wgsl", …)`), so a change runs the tests of those
modules, as a change to them would (`gate_modules.unit`), and not all of `rusty-render`.
A file others `#import` is followed through them, up to the ones Rust loads: the shader
composed is the text of all it imports.

- **`rusty-shadergen`** runs whole: it composes them all, in seconds.
- **A test that reads the file** (a Rust mirror of a constant), or the shader folder, runs
  by its module; a shared test helper that does cannot be placed.
- **A file most pipelines import** (`common.wgsl`), past `WIDEST` files of Rust, runs what
  names it and the smoke set.

Pure over the sources it is given (`load`, path from the shader folder down → text).
"""

from __future__ import annotations

import re
from pathlib import Path

import gate_modules
import gate_names
import gate_readers
from gate_modules import Picked
from gate_readers import Reader

SHADERS = "engine/shaders/"
COMPOSER = "rusty-shadergen"
#: Files of Rust past which a shader is in most pipelines: each brings its folder's tests, so
#: fewer than a name's. The forward pass's bindings are in 12, `common.wgsl` in 28.
WIDEST = 10
IMPORT = re.compile(r"^\s*#import\s+([\w:]+)", re.M)
NAMED = re.compile(r"^\s*#define_import_path\s+([\w:]+)", re.M)


def load(root: Path) -> dict[str, str]:
    return {f.relative_to(root / SHADERS).as_posix(): f.read_text(errors="replace")
            for f in sorted((root / SHADERS).rglob("*.wgsl"))}


def module(file: str, text: str) -> str:
    """The name others import `file` by: its own line, or its path (`common.wgsl` has none)."""
    named = NAMED.search(text)
    return named[1] if named else file.removesuffix(".wgsl").replace("/", "::")


def built_from(file: str, shaders: dict[str, str]) -> set[str]:
    """`file` and every shader that imports it, however far."""
    names = {f: module(f, text) for f, text in shaders.items()}
    imports = {f: IMPORT.findall(text) for f, text in shaders.items()}
    todo, seen = [file], set()
    while todo:
        at = todo.pop()
        if at in seen:
            continue
        seen.add(at)
        name = names.get(at, module(at, ""))
        todo += [f for f, used in imports.items() if any(u == name or u.startswith(name + "::") for u in used)]
    return seen


def naming(files: set[str], names: gate_names.Names, folder: bool = False) -> list[str]:
    """The Rust files with a string that names one of `files`, or, `folder`, the shader folder alone."""
    pattern = "|".join(rf"(?<![\w./-]){re.escape(f)}|(?<=\}}/){re.escape(f)}|engine/shaders/{re.escape(f)}" for f in sorted(files))
    if folder:
        pattern += r"|(?<![\w-])engine/shaders/?(?![\w/-])"
    found = re.compile(pattern)
    return [f for f, text in names.sources.items() if ("wgsl" in text or "shaders" in text)
            and any(found.search(s) for _, s in gate_readers.literals(gate_readers.code(text)))]


def select(path: str, names: gate_names.Names, shaders: dict[str, str]) -> Picked | None:
    """What a change to the shader `path` runs; `None`: a shared test helper reads it."""
    file = path.removeprefix(SHADERS)
    crate = lambda f: names.members[gate_readers.member_of(f, names.members)]  # noqa: E731
    direct = [f for f in naming({file}, names, folder=True) if crate(f) != COMPOSER]
    built = [f for f in naming(built_from(file, shaders), names) if crate(f) != COMPOSER and not gate_readers.is_test_file(f)]
    wide = len(built) > WIDEST
    out: list[Reader] = []
    for f in dict.fromkeys(direct if wide else direct + built):
        tests = gate_modules.tests_of(f, names)
        if gate_readers.is_test_file(f):
            if not tests and not gate_readers.holds_tests(f, names.sources):
                return None
            out += [Reader(f, crate(f), m) for m in tests]
        else:
            out += gate_modules.unit(f, names)
    why = f"{file}: most pipelines are built from it" if wide else None if out else "no pipeline or test names it"
    return Picked(list(dict.fromkeys(out)), whole=COMPOSER, smoke=why)
