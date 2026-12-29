#!/usr/bin/env python3
"""Which tests a changed `.rs` of a crate runs, for the gate plan (`gate_plan.py`, #3266).

A crate is no unit: `rusty-render` alone holds some two thousand tests, and a change to one
of its folders used to run them all. The unit is the **module folder**:

- **its own tests** (`unit`): those of the files that sit in the changed file's folder, and of
  the changed file's own submodules. The folder's other subfolders are units of their own.
  Directly under `src/`, where a folder is the crate, the file's own module.
- **the tests of the files that name it** (`gate_names.py`), one step out, in any crate: a
  dependent runs because it names what changed, not because it depends on it.

**A small crate runs whole** (all but `NARROWED`): its tests take seconds, and it is flat enough
that its files lean on each other. What names the change in other crates still runs by name.

A changed test file runs itself and the files that use it; one that is gone, its folder. A file everything goes through (a
crate root, a name too widely said) runs its own and the **smoke set** (`SMOKE`), and so does
a change no test is found for: a plan of no test would say nothing was asked.
Pure over the sources it is given.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from functools import lru_cache

import gate_names
import gate_readers
from gate_readers import Reader

#: Whole frames and whole ticks, for a change no single module's tests stand for: (file, module,
#: what it is the look at). Few and quick: the nightly run of `main` is the full look.
SMOKE = [
    ("tests/gpu/stills/scene.rs", "gpu::stills::scene", "whole frames of four games' scenes, their work counted"),
    ("tests/gpu/cascaded_shadows_screenshot.rs", "gpu::cascaded_shadows_screenshot", "a lit frame's sun shadows"),
    ("tests/gpu/play_restore.rs", "gpu::play_restore", "Play and Stop leave the frame a new renderer draws"),
    ("crates/render/src/gpu/pipelines/tests/lazy_tests.rs", "gpu::pipelines::lazy_tests", "every pipeline builds"),
    ("tests/demo_replay/mod.rs", "demo_replay::a_recorded_run_replays_bit_for_bit", "the sim is deterministic"),
    ("tests/bot_player_session.rs", "bot_player_session", "a scripted game plays to its end"),
    ("tests/scene_roundtrip.rs", "scene_roundtrip", "a scene saves and loads as it was"),
]
#: The crates whose tests are told apart. Every other's ran whole in under a minute: 34 s for
#: `rusty-lighting`, 16 s for `rusty-navigation`, 8 s and less for the rest (4 cores, the `dev`
#: suite, 2026-12-29), against minutes for these. One that grows past a minute joins them.
NARROWED = ("rusty", "rusty-dev", "rusty-render")
#: What says a file builds a pipeline, and the test that counts them all: a pass added to one
#: folder turned it red twice (#1847, #2228), and it names no pass.
BUILDS = re.compile(r"\bcreate_\w*pipeline\w*\b|\bLazyPipeline\b")
COUNTED = next(row for row in SMOKE if row[1].endswith("::lazy_tests"))[:2]
# The test modules a file declares, inline or in a file of their own.
TEST_MODULES = re.compile(r"#\[cfg\((?:all\(\s*)?test\b[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*([{;])")
ROOTS = ("lib.rs", "main.rs")


@dataclass(frozen=True)
class Picked:
    """The tests one changed file runs; `whole`, a crate whose tests cannot be told apart."""

    readers: list[Reader]
    whole: str | None = None
    smoke: str | None = None  # why the smoke set runs


def tests_of(path: str, names: gate_names.Names) -> list[str]:
    """The modules that hold `path`'s own tests."""
    text = names.sources.get(path, "")
    module = names.module(path)
    source = gate_readers.bare(text)
    declared = [name for name, _ in TEST_MODULES.findall(source)]
    if path.endswith(ROOTS) and module is None:
        return declared
    if module is None:
        return []
    first = TEST_MODULES.search(source)
    if gate_readers.HAS_TEST.search(source[:first.start()] if first else source):
        return [module]
    return [f"{module}::{name}" for name in declared]


@lru_cache(maxsize=None)
def every(crate: str, names: gate_names.Names) -> frozenset[str]:
    """The modules that hold each of `crate`'s tests."""
    return frozenset(m for f in names.sources if names.members[gate_readers.member_of(f, names.members)] == crate
                     for m in tests_of(f, names))


def folded(crate: str, modules: set[str], names: gate_names.Names) -> list[str]:
    """`modules` of `crate`, a folder whose every test module is among them said by its own name."""
    held = every(crate, names)
    out: set[str] = set()
    for module in modules:
        parts = module.split("::")
        above = ("::".join(parts[:n]) for n in range(1, len(parts)))
        out.add(next((a for a in above if a not in held
                      and {m for m in held if m.startswith(a + "::")} <= modules), module))
    return sorted(m for m in out if not any(m.startswith(o + "::") for o in out))


def unit(path: str, names: gate_names.Names) -> list[Reader]:
    """The tests of the folder `path` sits in, and of its own submodules."""
    directory = gate_readers.member_of(path, names.members)
    crate, top = names.members[directory], f"{directory}/src" if directory else "src"
    folder = path.rsplit("/", 1)[0]
    own = path.removesuffix(".rs") + "/"
    beside = [path] if folder == top else sorted(
        f for f in names.sources if f.rsplit("/", 1)[0] == folder or f.startswith(own))
    if folder == top:
        beside += sorted(f for f in names.sources if f.startswith(own))
    return [Reader(f, crate, module) for f in beside for module in tests_of(f, names)]


def smoke(names: gate_names.Names) -> list[Reader]:
    return [Reader(file, names.members[gate_readers.member_of(file, names.members)], module)
            for file, module, _ in SMOKE if file in names.sources]


def select(path: str, names: gate_names.Names) -> Picked:
    """What a change to the `.rs` at `path` runs."""
    directory = gate_readers.member_of(path, names.members)
    crate = names.members[directory]
    small = crate not in NARROWED
    root, binary = path.rsplit("/", 1)[-1] in ROOTS, gate_names.binary(path)
    tested = binary and gate_readers.HAS_TEST.search(names.sources.get(path, ""))  # no module names them
    if tested or names.module(path) is None and not root and not binary and not small:
        return Picked([], whole=crate)
    users, wide = (set(), ["the crate's root"]) if root else names.namers(path)
    out = []
    if not small and not binary:
        out = unit(path, names) if not gate_readers.is_test_file(path) else [
            Reader(path, crate, module) for module in tests_of(path, names)]
        out = out or unit(path, names)  # a helper of the folder's tests, or a test file that is gone
    for file in sorted(users):
        at = names.members[gate_readers.member_of(file, names.members)]
        if not small or at != crate:
            out += [Reader(file, at, module) for module in tests_of(file, names)]
    if crate == "rusty-render" and BUILDS.search(gate_readers.bare(names.sources.get(path, ""))):
        out.append(Reader(COUNTED[0], crate, COUNTED[1]))
    why = f"{path}: everything goes through {', '.join(wide[:3])}" if wide else None
    if not (out or small or wide):
        why = f"{path}: no test names it"
    return Picked(list(dict.fromkeys(out)), whole=crate if small else None, smoke=why)
